import Foundation

/// A release's page. One that's only set to be cut has a name and no ref.
struct ReleaseRoute: Hashable {
    var mac: String
    var project: String?
    var ref: String?
    var name: String?
}

/// The form that cuts a release: the project's next, or one that failed again.
struct CutRoute: Hashable {
    struct Again: Hashable {
        var name: String
        var notes: String?
    }

    var mac: String
    var project: String
    var again: Again?
}
