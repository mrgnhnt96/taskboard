import os
import UserNotifications

/// iOS runs this on each alert before showing it, also while the phone is locked.
final class AlertExtension: UNNotificationServiceExtension {
    private var showing: Showing?

    override func didReceive(_ request: UNNotificationRequest, withContentHandler show: @escaping (UNNotificationContent) -> Void) {
        let content = request.content.from()
        guard let worded = WordedAlert(content) else { return show(content) }
        let showing = Showing(content, show)
        self.showing = showing
        Task {
            await Categories.shared.add(worded)
            showing.show(worded.content)
        }
    }

    /// It's shown with numbers on its buttons, which the text has the answers of.
    override func serviceExtensionTimeWillExpire() { showing?.show() }
}

/// Shows a notification once, with its answers' words or without. The lock is what makes it safe to hand over.
private final class Showing: @unchecked Sendable {
    private let first: UNNotificationContent
    private let handler: (UNNotificationContent) -> Void
    private let isShown = OSAllocatedUnfairLock(initialState: false)

    init(_ first: UNNotificationContent, _ handler: @escaping (UNNotificationContent) -> Void) {
        (self.first, self.handler) = (first, handler)
    }

    func show(_ content: UNNotificationContent? = nil) {
        let isFirst = isShown.withLock { isShown in
            defer { isShown = true }
            return !isShown
        }
        if isFirst { handler(content ?? first) }
    }
}

/// Adds one at a time: several questions may come at once, and iOS only takes the whole set.
private actor Categories {
    static let shared = Categories()
    private var last: Task<Void, Never>?

    func add(_ worded: WordedAlert) async {
        let task = Task { [last] in
            await last?.value
            await AlertButtons.add([worded.category])
        }
        last = task
        await task.value
    }
}
