//! Windows: the print dialog is `PrintDlgExW` (the common dialog), and the pages go to the printer's device context as the
//! bitmaps `Windows.Data.Pdf` renders. Everything runs on its own thread, which the dialog's loop owns while it is open.

use std::mem::size_of;

use parallax::gpui::Window;
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::Data::Pdf::{PdfDocument, PdfPageRenderOptions};
use windows::Graphics::Imaging::BitmapEncoder;
use windows::Storage::StorageFile;
use windows::Storage::Streams::{DataReader, InMemoryRandomAccessStream};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Gdi::{
    BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteDC, GetDeviceCaps, HDC, HORZRES, SRCCOPY,
    StretchDIBits, VERTRES,
};
use windows::Win32::Storage::Xps::{DOCINFOW, EndDoc, EndPage, StartDocW, StartPage};
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx};
use windows::Win32::UI::Controls::Dialogs::{
    PD_NOPAGENUMS, PD_NOSELECTION, PD_RESULT_PRINT, PD_RETURNDC, PD_USEDEVMODECOPIESANDCOLLATE,
    PRINTDLGEXW, PrintDlgExW, START_PAGE_GENERAL,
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
    // SAFETY: the printer's context is live, and the header and pixels are the bitmap's own, as `StretchDIBits` reads them.
    let drawn = unsafe {
        StretchDIBits(
            printer,
            0,
            0,
            header.biWidth,
            header.biHeight.abs(),
            0,
            0,
            header.biWidth,
            header.biHeight.abs(),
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

/// Shows the dialog over `owner` and answers the printer's device context, or `None` when the person cancelled.
fn choose(owner: HWND) -> Result<Option<HDC>, Error> {
    let mut dialog = PRINTDLGEXW {
        lStructSize: size_of::<PRINTDLGEXW>() as u32,
        hwndOwner: owner,
        Flags: PD_RETURNDC | PD_NOPAGENUMS | PD_NOSELECTION | PD_USEDEVMODECOPIESANDCOLLATE,
        nStartPage: START_PAGE_GENERAL,
        ..Default::default()
    };
    // SAFETY: `dialog` is a whole PRINTDLGEXW that lives through the call, and the owner is the app's live window.
    unsafe { PrintDlgExW(&mut dialog) }.map_err(failed)?;
    // Each dialog result but Print is the person's no (Apply is not offered).
    Ok((dialog.dwResultAction == PD_RESULT_PRINT).then_some(dialog.hDC))
}

fn print(path: &str, job_name: &str, owner: HWND) -> Result<(), Error> {
    // The dialog is a COM user that wants a single-threaded apartment.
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
    let Some(printer) = choose(owner)? else {
        return Err(Error::CancelledByPerson);
    };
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
        let result = (|| {
            if StartDocW(printer, &job) <= 0 {
                return Err(Error::Failed("the printer would not start the job".into()));
            }
            for index in 0..document.PageCount().map_err(failed)? {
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
        let _ = DeleteDC(printer);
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
    // The path first, then the job name, a line each.
    let (path, job_name) = argument
        .unwrap_or_default()
        .split_once('\n')
        .unwrap_or_default();
    let (path, job_name) = (path.to_owned(), job_name.to_owned());
    // A raw handle is a number: the thread gets it as one.
    let owner = handle.hwnd.get();
    std::thread::spawn(move || {
        send.send(print(&path, &job_name, HWND(owner as *mut _)).map(|()| "done".to_owned()))
            .ok();
    });
    Ok(Open)
}
