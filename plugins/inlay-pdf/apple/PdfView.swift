import PDFKit
import parallax_inlay

/// Told after each layout: PDFKit can't go to a page before it has a size.
private final class LaidOutPdf: PDFView {
  var laidOut: () -> Void = {}
  #if canImport(UIKit)
  override func layoutSubviews() {
    super.layoutSubviews()
    laidOut()
  }
  #else
  override func layout() {
    super.layout()
    laidOut()
  }
  #endif
}

final class PdfViewInlay: PdfViewInlayBase {
  private let pdf = LaidOutPdf()
  /// `path` or `password` changed.
  private var isStale = false
  /// The page in view, once the document is at the app's page. Nil while that is still to come.
  private var shown: Int?
  private var pageObserver: NSObjectProtocol?

  override var view: PlatformView { pdf }

  override init() {
    super.init()
    pdf.autoScales = true
    pdf.delegate = self
    pdf.laidOut = { [weak self] in if self?.shown == nil { self?.turn() } }
    pageObserver = NotificationCenter.default.addObserver(forName: .PDFViewPageChanged, object: pdf, queue: .main) {
      [weak self] _ in MainActor.assumeIsolated { self?.pageChanged() }
    }
  }

  override func setDocumentAddress(_ path: String) { isStale = true }
  override func setPassword(_ password: String?) { isStale = true }
  override func setPageIndex(_ page: Int) { if !isStale { turn() } }

  override func propsChanged() {
    guard isStale else { return }
    isStale = false
    shown = nil
    pdf.document = nil
    guard !props.documentAddress.isEmpty else { return }
    guard let document = PDFDocument(url: URL(fileURLWithPath: props.documentAddress)) else {
      return sendLoadingFailedEvent("there is no PDF at \(props.documentAddress)")
    }
    guard !document.isLocked || document.unlock(withPassword: props.password ?? "") else {
      return sendLoadingFailedEvent("the PDF wants \(props.password == nil ? "a" : "another") password")
    }
    pdf.document = document
    turn()
    sendDocumentOpenedEvent(document.pageCount)
    firstFrameDrawn()
  }

  /// To the app's page.
  private func turn() {
    guard pdf.bounds.width > 0, let document = pdf.document, document.pageCount > 0 else { return }
    guard let page = document.page(at: min(max(props.pageIndex, 0), document.pageCount - 1)) else { return }
    // Until it is there, a page PDFKit passes is not the person's.
    shown = nil
    pdf.go(to: page)
    shown = current
  }

  private var current: Int? { pdf.currentPage.flatMap { pdf.document?.index(for: $0) } }

  private func pageChanged() {
    // Near the end the app's page may not reach the top, and another one counts as the current: not the person's doing.
    guard shown != nil, let current, current != shown else { return }
    shown = current
    if current != props.pageIndex { sendPageIndexChangedEvent(current) }
  }

  #if canImport(AppKit)
  /// PDFKit draws its pages in layers AppKit leaves white.
  override func takePictureForGlass(on canvas: PictureForGlassCanvas) async -> PictureForGlass {
    await canvas.drawOnMainThread { context in
      for page in pdf.visiblePages {
        let paper = page.bounds(for: pdf.displayBox)
        let shown = pdf.convert(paper, from: page)
        context.saveGState()
        context.setFillColor(.white)
        context.fill(shown)
        context.translateBy(x: shown.minX, y: shown.minY)
        context.scaleBy(x: shown.width / paper.width, y: shown.height / paper.height)
        page.draw(with: pdf.displayBox, to: context)
        context.restoreGState()
      }
      return true
    }
  }
  #endif

  override func willBeDestroyed() {
    super.willBeDestroyed()
    if let pageObserver { NotificationCenter.default.removeObserver(pageObserver) }
    pdf.laidOut = {}
    pdf.delegate = nil
    pdf.document = nil
  }
}

extension PdfViewInlay: PDFViewDelegate {
  /// PDFKit opens nothing itself once this is here.
  func pdfViewWillClick(onLink sender: PDFView, with url: URL) { sendLinkTappedEvent(url.absoluteString) }
}
