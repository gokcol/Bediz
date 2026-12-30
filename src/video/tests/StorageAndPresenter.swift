import Foundation

// Synthetic bytes exercise JSON escaping, partial base64 groups and payloads
// repeated across clip boundaries. No screen capture or camera access.
@main
struct StorageAndPresenter {
    static func main() throws {
        let picture = Data(repeating: 255, count: 127)
        var project = VideoEditProject(source: URL(fileURLWithPath: "/tmp/movie.mp4"), duration: 12_000)
        let art = VideoArtwork(kind: .image, text: "a/b\n\"frame\"", image: Data([255, 255, 255]),
                               frameReference: .init(picture: picture, objects: Data([1, 2])))
        precondition(project.addOverlay(art, over: 1_000..<8_000))
        precondition(project.split(at: 3_000))
        let original = project
        let excerpt = project.excerpt(2_000..<4_000)!
        precondition(excerpt.length == 2_000 && excerpt.clips.count == 2)
        precondition(excerpt.clips.first?.sourceStart == 2_000)
        precondition(excerpt.clips.last?.overlays.first?.end == 1_000)
        precondition(project.excerpt(4_000..<4_000) == nil && project == original)
        var longer = project
        precondition(longer.repeatRange(2_000..<4_000) && longer.length == original.length + 2_000)
        precondition(longer.moveClip(0, by: 1) && !longer.moveClip(0, by: -1))
        try longer.validate(sourceDuration: 12_000)
        try excerpt.validate(sourceDuration: 12_000)
        var card = VideoCard(style: .photo)
        card.image = picture
        precondition(project.insert([.init(length: 2_000, card: card),
                                     .init(length: 2_000, freeze: picture)], at: project.length))
        let stored = try project.projectData()
        let restored = try JSONDecoder().decode(VideoEditProject.self, from: stored)
        precondition(restored == project)
        try project.checkStorage(maximum: stored.count)
        do {
            try project.checkStorage(maximum: stored.count - 1)
            preconditionFailure("A one-byte overflow passed the edit check")
        } catch VideoEditError.projectTooLarge {}

        // A split should count each artwork, but only one editable reference.
        var edited = project
        precondition(edited.split(at: 5_000))
        do {
            try edited.checkStorage(maximum: stored.count)
            preconditionFailure("An oversized split passed the edit check")
        } catch VideoEditError.projectTooLarge {}
        let next = try edited.projectData()
        try edited.checkStorage(maximum: next.count)
        let prior = try project.projectData()
        precondition(prior.count == stored.count)

        // Exercise the production 128 MB limit using repeated slices that
        // share memory here, but would each be written separately on disk.
        var history = VideoEditHistory()
        try history.record(from: project, to: edited)
        precondition(history.undo(edited) == project)
        let still = VideoEditClip(length: 1000, freeze: Data(repeating: 0, count: 1_024 * 1_024))
        var oversized = project
        precondition(oversized.insert(Array(repeating: still, count: 97), at: 0))
        do {
            try history.record(from: project, to: oversized)
            preconditionFailure("A video larger than 128 MB was accepted")
        } catch VideoEditError.projectTooLarge {}
        precondition(!history.canUndo && history.canRedo)
        precondition(history.redo(project) == edited)
        precondition(history.undo(edited) == project)

        var camera = PresenterFrame<Int>()
        precondition(camera.current(at: 0) == nil)
        camera.receive(1, at: 1_000_000_000)
        precondition(camera.current(at: 2_999_999_999) == 1)
        precondition(camera.current(at: 3_000_000_000) == nil)
        camera.receive(1, at: 3_000_000_001)
        precondition(camera.current(at: 3_000_000_002) == 1)
    }
}
