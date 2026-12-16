//! Windows: the print dialog is `PrintDlgExW` (the common dialog), and the pages go to the printer's device context as the
//! bitmaps `Windows.Data.Pdf` renders. The dialog opens on the window's own thread; the pages print on a thread of their own.

use std::mem::size_of;

use parallax::gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Graphics::Imaging::BitmapEncoder;
use windows::Storage::StorageFile;
use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    AbortPrinter, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteDC, GetDeviceCaps, HDC,
    HORZRES, SRCCOPY, StretchDIBits, VERTRES,
};
use windows::Win32::Storage::Xps::{DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::UI::Controls::Dialogs::{
    PD_NOCURRENTPAGE, PD_NOSELECTION, PD_PAGENUMS, PD_RESULT_PRINT, PD_RETURNDC,
    PD_USEDEVMODECOPIESANDCOLLATE, PRINTDLGEXW, PRINTPAGERANGE, PrintDlgExW, START_PAGE_GENERAL,
};
use windows::core::{HSTRING, PCWSTR};

use crate::{Answer, Error};

/// Nothing to close: the dialog answers.
pub(crate) struct Open;

fn failed(error: windows::core::Error) -> Error {
    Error::Failed(error.message())
}

/// The bytes of a BMP file: `Windows.Data.Pdf`'s page drawn `width` pixels wide.
fn page_bitmap(
    document: &PdfDocument,
    index: u32,
    width: u32,
    height: u32,
) -> windows::core::Result<Vec<u8>> {
    let page = document.GetPage(index)?;
    let options = PdfPageRenderOptions::new()?;
    let size = page.Size()?;
    // Fits the page's shape inside the printable area.
    let scale = (width as f32 / size.Width).min(height as f32 / size.Height);
    options.SetDestinationWidth((size.Width * scale) as u32)?;
    options.SetDestinationHeight((size.Height * scale) as u32)?;
    options.SetBitmapEncoderId(BitmapEncoder::BmpEncoderId()?)?;
    let stream = InMemoryRandomAccessStream::new()?;
    page.RenderWithOptionsToStreamAsync(&stream, &options)?
        .join()?;
    let length = stream.Size()? as u32;
    let reader = DataReader::CreateDataReader(&stream.GetInputStreamAt(0)?)?;
    reader.LoadAsync(length)?.join()?;
    let mut bytes = vec![0; length as usize];
    reader.ReadBytes(&mut bytes)?;
    Ok(bytes)
}

/// Draws a BMP file's pixels at the top left of the page.
fn draw(printer: HDC, bmp: &[u8]) -> Result<(), Error> {
    // A BITMAPFILEHEADER (14 bytes, the pixels' offset at 10), then the BITMAPINFO, then the pixels.
    let too_short = || Error::Failed("the page's bitmap is cut short".into());
    let offset = u32::from_le_bytes(
        bmp.get(10..14)
            .ok_or_else(too_short)?
            .try_into()
            .map_err(|_| too_short())?,
    ) as usize;
    let info = bmp
        .get(14..)
        .filter(|info| info.len() >= size_of::<BITMAPINFOHEADER>())
        .ok_or_else(too_short)?;
    let pixels = bmp.get(offset..).ok_or_else(too_short)?;
    // SAFETY: `info` holds a whole BITMAPINFOHEADER (checked), which is read unaligned; `pixels` is the bitmap's data.
    let header = unsafe { std::ptr::read_unaligned(info.as_ptr().cast::<BITMAPINFOHEADER>()) };
    // GDI trusts this header and the pixel extent: the renderer's word is checked against the buffer,
    // or a malformed BMP becomes a native over-read inside StretchDIBits.
    let insane = || Error::Failed("the page's bitmap header does not fit its pixels".into());
    // Shape first: `row_bytes` multiplies the width, and a negative width sign-extends
    // to ~2^64 — computing it before this check overflows (panic in debug) instead of
    // returning the error the guard exists to give.
    if header.biSize < size_of::<BITMAPINFOHEADER>() as u32
        || header.biPlanes != 1
        || header.biCompression != 0
        || !matches!(header.biBitCount, 24 | 32)
        || header.biWidth <= 0
        || header.biHeight == 0
        || offset < 14 + header.biSize as usize
    {
        return Err(insane());
    }
    let height = header.biHeight.unsigned_abs();
    let row_bytes = (header.biWidth as u64 * header.biBitCount as u64).div_ceil(32) * 4;
    if row_bytes
        .checked_mul(height as u64)
        .is_none_or(|need| need > pixels.len() as u64)
    {
        return Err(insane());
    }
    // SAFETY: the printer's context is live, and the header and pixels are the bitmap's own, as `StretchDIBits` reads them.
    let drawn = unsafe {
        StretchDIBits(
            printer,
            0,
            0,
            header.biWidth,
            height as i32,
            0,
            0,
            header.biWidth,
            height as i32,
            Some(pixels.as_ptr().cast()),
            info.as_ptr().cast::<BITMAPINFO>(),
            DIB_RGB_COLORS,
            SRCCOPY,
        )
    };
    match drawn {
        0 => Err(Error::Failed("the printer took no pixels".into())),
        _ => Ok(()),
    }
}

/// The most page ranges the dialog may hand back ("1-3, 5, 8-9" is three).
const MAX_RANGES: usize = 16;
/// The dialog's page box takes pages up to this one; the pages the PDF lacks are dropped after.
const MAX_PAGE: u32 = 65535;

/// What the person chose: the printer's device context, and the 1-based page ranges (empty means all pages).
struct Choice {
    printer: HDC,
    ranges: Vec<(u32, u32)>,
}

/// Shows the dialog over `owner` and answers the choice, or `None` when the person cancelled. Runs on the thread that
/// owns `owner`: a modal dialog's owner is disabled while it is open, and `PrintDlgEx`'s `hwndOwner` must be a live
/// window (https://learn.microsoft.com/windows/win32/api/commdlg/ns-commdlg-printdlgexw), so the window's thread runs the
/// dialog's loop. There is no selection or current page in a PDF, so those are not offered.
fn choose(owner: HWND) -> Result<Option<Choice>, Error> {
    let mut ranges = [PRINTPAGERANGE::default(); MAX_RANGES];
    let mut dialog = PRINTDLGEXW {
        lStructSize: size_of::<PRINTDLGEXW>() as u32,
        hwndOwner: owner,
        Flags: PD_RETURNDC | PD_NOSELECTION | PD_NOCURRENTPAGE | PD_USEDEVMODECOPIESANDCOLLATE,
        nPageRanges: 0,
        nMaxPageRanges: MAX_RANGES as u32,
        lpPageRanges: ranges.as_mut_ptr(),
        nMinPage: 1,
        nMaxPage: MAX_PAGE,
        nStartPage: START_PAGE_GENERAL,
        ..Default::default()
    };
    // SAFETY: `dialog` is a whole PRINTDLGEXW that lives through the call, `ranges` is the `nMaxPageRanges` entries
    // `lpPageRanges` points at, and the owner is the app's live window on this thread.
    unsafe { PrintDlgExW(&mut dialog) }.map_err(failed)?;
    // Each dialog result but Print is the person's no (Apply is not offered).
    if dialog.dwResultAction != PD_RESULT_PRINT {
        return Ok(None);
    }
    // "All" leaves PD_PAGENUMS off; "Pages" sets it, with `nPageRanges` ranges filled in.
    let chosen = if dialog.Flags.0 & PD_PAGENUMS.0 != 0 {
        &ranges[..(dialog.nPageRanges as usize).min(MAX_RANGES)]
    } else {
        &[]
    };
    Ok(Some(Choice {
        printer: dialog.hDC,
        ranges: chosen
            .iter()
            .map(|range| (range.nFromPage, range.nToPage))
            .collect(),
    }))
}

/// The 0-based indexes of the pages to print, in the order chosen, out of `count`.
fn pages(ranges: &[(u32, u32)], count: u32) -> Vec<u32> {
    if ranges.is_empty() {
        return (0..count).collect();
    }
    ranges
        .iter()
        .flat_map(|&(from, to)| from.max(1)..=to.min(count))
        .map(|page| page - 1)
        .collect()
}

fn print(path: &str, job_name: &str, choice: Choice) -> Result<(), Error> {
    let Choice { printer, ranges } = choice;
    let result = print_job(path, job_name, printer, &ranges);
    // SAFETY: the context is the dialog's, which this call owns and deletes once here,
    // on every path (a failed load used to leak it).
    unsafe {
        let _ = DeleteDC(printer);
    }
    result
}

fn print_job(path: &str, job_name: &str, printer: HDC, ranges: &[(u32, u32)]) -> Result<(), Error> {
    // The WinRT calls below want COM on this thread.
    // SAFETY: the thread is this call's own, initialised once and ended with it.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
        .ok()
        .map_err(failed)?;
    let file = StorageFile::GetFileFromPathAsync(&HSTRING::from(path))
        .and_then(|operation| operation.join())
        .map_err(|error| Error::BadFile(error.message()))?;
    let document = PdfDocument::LoadFromFileAsync(&file)
        .and_then(|operation| operation.join())
        .map_err(|error| Error::BadFile(error.message()))?;
    // SAFETY: the context is the dialog's, which this call owns and deletes once; `name` outlives `StartDocW`.
    unsafe {
        let name = HSTRING::from(job_name);
        let job = DOCINFOW {
            cbSize: size_of::<DOCINFOW>() as i32,
            lpszDocName: PCWSTR(name.as_ptr()),
            ..Default::default()
        };
        let (width, height) = (
            GetDeviceCaps(Some(printer), HORZRES) as u32,
            GetDeviceCaps(Some(printer), VERTRES) as u32,
        );
        let mut started = false;
        let result = (|| {
            if StartDocW(printer, &job) <= 0 {
                return Err(Error::Failed("the printer would not start the job".into()));
            }
            started = true;
            for index in pages(ranges, document.PageCount().map_err(failed)?) {
                let bitmap = page_bitmap(&document, index, width, height).map_err(failed)?;
                if StartPage(printer) <= 0 {
                    return Err(Error::Failed("the printer would not start a page".into()));
                }
                draw(printer, &bitmap)?;
                if EndPage(printer) <= 0 {
                    return Err(Error::Failed("the printer would not end a page".into()));
                }
            }
            if EndDoc(printer) <= 0 {
                return Err(Error::Failed("the printer would not end the job".into()));
            }
            Ok(())
        })();
        // A job that started but did not end is the spooler's to abort, not to dangle.
        if result.is_err() && started {
            let _ = AbortPrinter(printer);
        }
        result
    }
}

pub(crate) fn call(
    name: &str,
    argument: Option<&str>,
    send: Answer,
    window: &Window,
) -> Result<Open, Error> {
    if name != "print_pdf" {
        return Err(Error::NotAvailable);
    }
    let Ok(RawWindowHandle::Win32(handle)) =
        HasWindowHandle::window_handle(window).map(|handle| handle.as_raw())
    else {
        return Err(Error::Failed("the app's window is gone".into()));
    };
    let (path, job_name) = crate::print_args(argument);
    // The dialog opens here, on the window's thread; only the printing leaves it.
    let Some(choice) = choose(HWND(handle.hwnd.get() as *mut _))? else {
        return Err(Error::CancelledByPerson);
    };
    // A device context is a number the worker thread owns from here, and deletes.
    let (printer, ranges) = (choice.printer.0 as usize, choice.ranges);
    std::thread::spawn(move || {
        let choice = Choice {
            printer: HDC(printer as *mut _),
            ranges,
        };
        send.send(print(&path, &job_name, choice).map(|()| "done".to_owned()))
            .ok();
    });
    Ok(Open)
}
