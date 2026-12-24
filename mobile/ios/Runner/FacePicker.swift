import UIKit

/// iOS's photo picker with its square crop, for a Mac's picture.
final class SquarePicker: Picking<UIImage>, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
    /// As large as a notification shows it opened, and small enough to read while one comes in.
    private static let side = 600.0

    /// A JPEG. Nil when the owner changed their mind.
    func pick() async -> Data? {
        let picker = UIImagePickerController()
        picker.sourceType = .photoLibrary
        picker.allowsEditing = true
        picker.delegate = self
        return await present(picker).flatMap(Self.square)
    }

    /// The crop isn't always quite square.
    private static func square(_ picture: UIImage) -> Data? {
        guard picture.size.width > 0, picture.size.height > 0 else { return nil }
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        format.opaque = true
        let scale = side / min(picture.size.width, picture.size.height)
        let size = CGSize(width: picture.size.width * scale, height: picture.size.height * scale)
        return UIGraphicsImageRenderer(size: CGSize(width: side, height: side), format: format).jpegData(withCompressionQuality: 0.85) { _ in
            picture.draw(in: CGRect(origin: CGPoint(x: (side - size.width) / 2, y: (side - size.height) / 2), size: size))
        }
    }

    func imagePickerController(
        _ picker: UIImagePickerController, didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]
    ) {
        picker.dismiss(animated: true)
        finish((info[.editedImage] ?? info[.originalImage]) as? UIImage)
    }

    func imagePickerControllerDidCancel(_ picker: UIImagePickerController) {
        picker.dismiss(animated: true)
        finish(nil)
    }
}

/// iOS's emoji keyboard, for one emoji. Flutter can't ask for that keyboard, so a field nobody sees does.
@MainActor
final class EmojiKeyboard: UITextField, UITextFieldDelegate {
    private static weak var shown: EmojiKeyboard?
    private var done: CheckedContinuation<String?, Never>?

    /// Nil when the owner changed their mind. An owner who turned the emoji keyboard off gets their usual one.
    static func pick() async -> String? {
        close()
        guard let over = FilePreview.top?.view else { return nil }
        let field = EmojiKeyboard(frame: CGRect(x: 0, y: 0, width: 1, height: 1))
        field.delegate = field
        field.alpha = 0.02
        field.accessibilityLabel = "Emoji"
        let bar = UIToolbar()
        bar.items = [.flexibleSpace(), UIBarButtonItem(systemItem: .done, primaryAction: UIAction { [weak field] _ in field?.resignFirstResponder() })]
        bar.sizeToFit()
        field.inputAccessoryView = bar
        over.addSubview(field)
        shown = field
        return await withCheckedContinuation { done in
            field.done = done
            if !field.becomeFirstResponder() { field.finish(nil) }
        }
    }

    static func close() {
        shown?.resignFirstResponder()
        shown?.finish(nil)
    }

    private func finish(_ emoji: String?) {
        let done = done
        self.done = nil
        removeFromSuperview()
        done?.resume(returning: emoji)
    }

    override var textInputMode: UITextInputMode? {
        UITextInputMode.activeInputModes.first { $0.primaryLanguage == "emoji" } ?? super.textInputMode
    }

    /// Without one of its own, iOS brings back the keyboard that was used last.
    override var textInputContextIdentifier: String? { "emoji" }

    func textField(_: UITextField, shouldChangeCharactersIn _: NSRange, replacementString words: String) -> Bool {
        if let emoji = words.last(where: \.isEmoji) {
            finish(String(emoji))
            resignFirstResponder()
        }
        return false
    }

    func textFieldDidEndEditing(_: UITextField) { finish(nil) }
}

extension Character {
    /// Digits and signs count as emoji to Unicode, until something after them makes them one.
    var isEmoji: Bool {
        guard let first = unicodeScalars.first else { return false }
        return first.properties.isEmojiPresentation || first.properties.isEmoji && unicodeScalars.contains { $0.value == 0xFE0F }
    }
}
