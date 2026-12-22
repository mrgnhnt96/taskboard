import UserNotifications

/// The buttons notifications have. The app and its extension both set them, so this is in both and needs nothing else.
enum AlertButtons {
    static let reply = "tb.reply", again = "tb.again", question = "tb.open"
    static let options = ["tb.option.0", "tb.option.1", "tb.option.2"]
    /// The app's own notification, that an answer wasn't sent.
    static let unsent = "tb.unsent"

    /// The contract's categories, and the app's own. The options are numbers here: only the extension knows their words.
    static var fixed: Set<UNNotificationCategory> {
        var all = [
            category("tb.question", [answer]),
            category(unsent, [
                UNNotificationAction(identifier: again, title: "Try again", options: .authenticationRequired),
                UNNotificationAction(identifier: question, title: "Open the question", options: .foreground),
            ]),
        ]
        all += ["tb.question.open", "tb.approve", "tb.broken", "tb.idle", "tb.finished"].map { category($0, []) }
        for count in 1...options.count {
            let numbers = (1...count).map(String.init)
            all += [category("tb.question.\(count)", choices(numbers) + [answer]), category("tb.pick.\(count)", choices(numbers))]
        }
        return Set(all)
    }

    static func category(_ id: String, _ actions: [UNNotificationAction]) -> UNNotificationCategory {
        UNNotificationCategory(identifier: id, actions: actions, intentIdentifiers: [])
    }

    static func choices(_ titles: [String]) -> [UNNotificationAction] {
        zip(options, titles).map { UNNotificationAction(identifier: $0, title: $1, options: .authenticationRequired) }
    }

    static var answer: UNNotificationAction {
        UNTextInputNotificationAction(
            identifier: reply, title: "Reply…", options: .authenticationRequired, textInputButtonTitle: "Send", textInputPlaceholder: ""
        )
    }

    /// Adds these to the ones iOS has, and comes back once it has them.
    static func add(_ new: Set<UNNotificationCategory>) async {
        let centre = UNUserNotificationCenter.current(), ids = Set(new.map(\.identifier))
        var all = await centre.notificationCategories().filter { !ids.contains($0.identifier) }
        // Each question adds one. The ones whose notification is gone go, a lot at a time.
        if all.count > 100 {
            let used = await Set(centre.deliveredNotifications().map(\.request.content.categoryIdentifier) + fixed.map(\.identifier))
            all = all.filter { used.contains($0.identifier) }
        }
        centre.setNotificationCategories(all.union(new))
        // Setting them doesn't wait. Reading them back does.
        _ = await centre.notificationCategories()
    }
}

/// A question's notification with its answers' words on the buttons. Nothing changes either one after this.
struct WordedAlert: @unchecked Sendable {
    /// The longest answer that's sure to fit on a button.
    static let fits = 32

    let content: UNNotificationContent
    let category: UNNotificationCategory

    /// Nil for one without answers to pick, which stays as it is.
    init?(_ first: UNNotificationContent) {
        guard let tb = first.userInfo["tb"] as? [String: Any], let mac = tb["mac"] as? String, let key = tb["key"] as? String,
              let ask = tb["ask"] as? [String: Any], let options = ask["options"] as? [String],
              (1...AlertButtons.options.count).contains(options.count), first.categoryIdentifier.hasSuffix(".\(options.count)"),
              let content = first.mutableCopy() as? UNMutableNotificationContent
        else { return nil }
        let takesWords = ask["picker"] as? Bool != true
        category = AlertButtons.category(
            "\(first.categoryIdentifier).\(mac).\(key)", AlertButtons.choices(options) + (takesWords ? [AlertButtons.answer] : [])
        )
        content.categoryIdentifier = category.identifier
        // A long answer may be cut on its button, so the text keeps them all.
        let list = options.enumerated().map { "\n\($0 + 1). \($1)" }.joined()
        if options.allSatisfy({ $0.count <= Self.fits }), content.body.hasSuffix(list) { content.body.removeLast(list.count) }
        self.content = content
    }
}
