// The popup menu at a point (popup_menu) and an element's context menu (.native_context_menu). Parallax's glue around
// react-native-menu's MenuViewImplementation (MenuViewImplementation.swift) and RCTMenuAction (RCTMenuItem.swift):
// the rows arrive as its action dictionaries (JSON from src/menu.rs), so both draw UIKit's context menu, check marks
// included.
// - popup_menu: a MenuViewImplementation button at the point, opened from code with `performPrimaryAction()`
//   (iOS 17.4); before that, UIEditMenuInteraction (no check marks).
// - .native_context_menu: one UIContextMenuInteraction on GPUI's view (patch 0135 lets it begin). Rust (src/ios.rs)
//   says whether a context menu's region is under the press (GPUI's hit test), builds its rows when it opens and
//   gets the choice; the lifted preview is that region of GPUI's view.

import UIKit

// Rust's side (src/ios.rs), plain C types only.
@_silgen_name("parallax_system_answer_menu")
func rustAnswerMenu(_ token: UInt64, _ id: UnsafePointer<CChar>?)
@_silgen_name("parallax_system_context_menu_at")
func rustContextMenuAt(_ view: UnsafeMutableRawPointer, _ x: Double, _ y: Double, _ region: UnsafeMutablePointer<CGRect>) -> Bool
@_silgen_name("parallax_system_context_menu_rows")
func rustContextMenuRows() -> UnsafeMutablePointer<CChar>?
@_silgen_name("parallax_system_context_menu_chosen")
func rustContextMenuChosen(_ id: UnsafePointer<CChar>)
@_silgen_name("parallax_system_free_string")
func rustFreeString(_ text: UnsafeMutablePointer<CChar>)

/// RCTMenuAction's dictionaries from Rust's JSON.
func parallaxMenuActions(_ json: String) -> [NSDictionary] {
    guard let data = json.data(using: .utf8),
          let actions = (try? JSONSerialization.jsonObject(with: data)) as? [NSDictionary] else {
        return []
    }
    return actions
}

/// The actions as UIMenu children whose handler gets each action's id.
func parallaxMenuElements(_ json: String, _ handler: @escaping (String) -> Void) -> [UIMenuElement] {
    parallaxMenuActions(json).map { details in
        RCTMenuAction(details: details).createUIMenuElement { action in handler(action.identifier.rawValue) }
    }
}

/// One popup menu's answer, given once: the chosen action's id, or nil when it was dismissed.
final class ParallaxMenuAnswer {
    let token: UInt64
    private var answered = false

    init(token: UInt64) {
        self.token = token
    }

    func answer(_ id: String?) {
        if answered { return }
        answered = true
        if let id = id {
            id.withCString { rustAnswerMenu(token, $0) }
        } else {
            rustAnswerMenu(token, nil)
        }
    }

    /// A menu closing: a choice's handler runs once the close animation is done, so the dismissal answers after it.
    func closed(_ animator: UIContextMenuInteractionAnimating?, then: @escaping () -> Void) {
        let dismiss = { [self] in
            DispatchQueue.main.async {
                self.answer(nil)
                then()
            }
        }
        guard let animator = animator else { return dismiss() }
        animator.addCompletion(dismiss)
    }
}

/// The popup menu from iOS 17.4: react-native-menu's button, one point at the press, opened from code.
@available(iOS 17.4, *)
final class ParallaxPopupButton: MenuViewImplementation {
    var popup: ParallaxMenuAnswer?
    /// Set when UIKit actually displays the menu: `performPrimaryAction` gives no answer of its own.
    private(set) var presented = false

    override func contextMenuInteraction(_ interaction: UIContextMenuInteraction, willDisplayMenuFor configuration: UIContextMenuConfiguration, animator: UIContextMenuInteractionAnimating?) {
        presented = true
    }

    override func sendButtonAction(_ action: UIAction) {
        popup?.answer(action.identifier.rawValue)
    }

    override func contextMenuInteraction(_ interaction: UIContextMenuInteraction, willEndFor configuration: UIContextMenuConfiguration, animator: UIContextMenuInteractionAnimating?) {
        super.contextMenuInteraction(interaction, willEndFor: configuration, animator: animator)
        popup?.closed(animator) { [weak self] in self?.removeFromSuperview() }
    }
}

/// The popup menu before iOS 17.4: UIEditMenuInteraction at the point.
final class ParallaxPopupMenu: NSObject, UIEditMenuInteractionDelegate {
    let popup: ParallaxMenuAnswer
    let json: String
    /// Set when UIKit asks for the menu to present (it does not when it refuses).
    private(set) var presented = false

    init(popup: ParallaxMenuAnswer, json: String) {
        self.popup = popup
        self.json = json
    }

    func editMenuInteraction(_ interaction: UIEditMenuInteraction, menuFor configuration: UIEditMenuConfiguration, suggestedActions: [UIMenuElement]) -> UIMenu? {
        presented = true
        let children = parallaxMenuElements(json) { [weak self] id in self?.popup.answer(id) }
        return UIMenu(title: "", identifier: nil, children: children)
    }

    func editMenuInteraction(_ interaction: UIEditMenuInteraction, willDismissMenuFor configuration: UIEditMenuConfiguration, animator: UIEditMenuInteractionAnimating) {
        // A choice runs its handler before the menu goes; otherwise it was dismissed.
        animator.addCompletion { [weak self] in
            self?.popup.answer(nil)
            interaction.view?.removeInteraction(interaction)
            // A menu opened from this one's choice may be the one kept now: only this menu lets go of itself.
            if ParallaxPopupMenus.shown === self {
                ParallaxPopupMenus.shown = nil
            }
        }
    }
}

/// The edit menu shown, kept alive here: UIEditMenuInteraction holds its delegate weakly (UIKit forces the state).
enum ParallaxPopupMenus {
    static var shown: NSObject?
}

/// Shows a menu of `json`'s actions at (x, y) in GPUI's view; the choice (or nil) goes to Rust with `token`.
/// Returns whether UIKit presented (or already answered): Rust frees its presentation slot on `false`,
/// and a menu that never presented would never answer the token at all.
@_cdecl("parallax_system_popup_menu")
public func parallaxPopupMenu(_ token: UInt64, _ viewPointer: UnsafeMutableRawPointer, _ x: Double, _ y: Double, _ json: UnsafePointer<CChar>) -> Bool {
    let view = Unmanaged<UIView>.fromOpaque(viewPointer).takeUnretainedValue()
    let json = String(cString: json)
    let popup = ParallaxMenuAnswer(token: token)
    // UIKit shows no menu without rows, and then never says it closed: answer the dismissal now.
    if parallaxMenuElements(json, { _ in }).isEmpty {
        popup.answer(nil)
        return true
    }
    if #available(iOS 17.4, *) {
        let button = ParallaxPopupButton(frame: CGRect(x: x, y: y, width: 1, height: 1))
        button.popup = popup
        button.actions = parallaxMenuActions(json)
        view.addSubview(button)
        button.performPrimaryAction()
        return button.presented
    }
    let delegate = ParallaxPopupMenu(popup: popup, json: json)
    ParallaxPopupMenus.shown = delegate
    let interaction = UIEditMenuInteraction(delegate: delegate)
    view.addInteraction(interaction)
    interaction.presentEditMenu(with: UIEditMenuConfiguration(identifier: nil, sourcePoint: CGPoint(x: x, y: y)))
    return delegate.presented
}

/// GPUI's view's context menus: UIKit's long press (or secondary click) over a region Rust names opens its menu,
/// as react-native-menu's MenuViewImplementation does over its own view (`configurationForMenuAtLocation`).
final class ParallaxContextMenu: NSObject, UIContextMenuInteractionDelegate {
    /// The pressed region, in the view's coordinates: the lifted preview's shape.
    private var region = CGRect.zero

    func contextMenuInteraction(_ interaction: UIContextMenuInteraction, configurationForMenuAtLocation location: CGPoint) -> UIContextMenuConfiguration? {
        guard let view = interaction.view else { return nil }
        var region = CGRect.zero
        guard rustContextMenuAt(Unmanaged.passUnretained(view).toOpaque(), location.x, location.y, &region) else {
            return nil
        }
        self.region = region
        return UIContextMenuConfiguration(identifier: nil, previewProvider: nil) { _ in
            guard let json = rustContextMenuRows() else { return nil }
            defer { rustFreeString(json) }
            let children = parallaxMenuElements(String(cString: json)) { id in id.withCString { rustContextMenuChosen($0) } }
            return UIMenu(title: "", identifier: nil, children: children)
        }
    }

    func contextMenuInteraction(_ interaction: UIContextMenuInteraction, previewForHighlightingMenuWithConfiguration configuration: UIContextMenuConfiguration) -> UITargetedPreview? {
        preview(interaction)
    }

    func contextMenuInteraction(_ interaction: UIContextMenuInteraction, previewForDismissingMenuWithConfiguration configuration: UIContextMenuConfiguration) -> UITargetedPreview? {
        preview(interaction)
    }

    /// The region of GPUI's view, lifted: the view itself, shown only inside the region's rounded rectangle.
    private func preview(_ interaction: UIContextMenuInteraction) -> UITargetedPreview? {
        guard let view = interaction.view, view.window != nil, !region.isEmpty else { return nil }
        let parameters = UIPreviewParameters()
        parameters.visiblePath = UIBezierPath(roundedRect: region, cornerRadius: 8)
        return UITargetedPreview(view: view, parameters: parameters)
    }
}

private var parallaxContextMenuKey: UInt8 = 0

/// Gives GPUI's view its context menu interaction, once; the view keeps the delegate (the interaction holds it
/// weakly).
@_cdecl("parallax_system_context_menu_install")
public func parallaxContextMenuInstall(_ viewPointer: UnsafeMutableRawPointer) {
    let view = Unmanaged<UIView>.fromOpaque(viewPointer).takeUnretainedValue()
    if objc_getAssociatedObject(view, &parallaxContextMenuKey) != nil {
        return
    }
    let delegate = ParallaxContextMenu()
    objc_setAssociatedObject(view, &parallaxContextMenuKey, delegate, .OBJC_ASSOCIATION_RETAIN_NONATOMIC)
    view.addInteraction(UIContextMenuInteraction(delegate: delegate))
}
