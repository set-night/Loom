import CLoomHost
import Foundation
import LoomCore

final class SwipeIcon {
    let name: String
    let picture = loom_image_create()
    let size: CGSize, offset: CGFloat, isFlipped: Bool
    private let play: (Bool) -> Void
    private(set) var isPlaying = false

    init(_ id: String, size: CGSize, offset: CGFloat, isFlipped: Bool, play: @escaping (Bool) -> Void) {
        (name, self.size, self.offset, self.isFlipped, self.play) = ("swipe:\(picture):" + id, size, offset, isFlipped, play)
    }

    deinit { loom_image_close(picture) }

    func setPlaying(_ playing: Bool) {
        guard isPlaying != playing else { return }
        isPlaying = playing
        play(playing)
    }
}

final class RowSwipe {
    weak var element: Element?
    let id: String
    let icons: [SwipeIcon?]
    var state: LoomRustSwipe

    init(_ e: Element, _ row: LoomRustSwipe, icons: [SwipeIcon?]) {
        (element, id, state, self.icons) = (e, e.style.id, row, icons)
    }

    func playIcons() {
        for (button, icon) in zip(state.buttons, icons) { icon?.setPlaying(button.plays) }
    }

    func stopIcons() { icons.forEach { $0?.setPlaying(false) } }
}

final class RowSwipes {
    private struct WheelStart {
        private var last: Double?
        private(set) var isFirst = true

        mutating func note(at time: Double, within timeout: Double) {
            isFirst = last.map { time < $0 || time - $0 > timeout } ?? true
            last = time
        }

        mutating func end() { (last, isFirst) = (nil, true) }
    }

    private let clock: Clock
    var perform: (Int32, Element, [Value]) -> Void = { _, _, _ in }
    var closeRows: (() -> Bool)?
    var reducesMotion: () -> Bool = { false }
    var allows: ((CGFloat) -> Bool)?
    var needsHorizontalStart = false
    var isInverted: () -> Bool = { true }
    private var start = WheelStart()
    var makeIcon: ((String, LoomColor, CGFloat) -> SwipeIcon?)?
    var onChange: ((String?) -> Void)?
    private var shownId: String?
    private(set) var open: RowSwipe? { didSet { noteChange() } }
    private var closing: [RowSwipe] = [] { didSet { noteChange() } }
    private var held: LoomRustSwipe.Kind?
    private var view: (element: Element, distance: CGFloat)?

    init(clock: Clock) { self.clock = clock }

    var tracks: Bool { held != nil || view != nil }
    var tracksRow: Bool { held == .row }
    var tracksReveal: Bool { tracksRow || held == .drag }
    var elements: [Element] { ([open] + closing).compactMap { $0?.element } }
    var isEmpty: Bool { open == nil && closing.isEmpty }

    func noteWheel(within timeout: Double) { start.note(at: clock.now, within: timeout) }
    func endWheel() { start.end() }
    func mayBeginRow(dx: Double, dy: Double) -> Bool { !needsHorizontalStart || start.isFirst && dy == 0 && dx != 0 }

    private func noteChange() {
        let id = (open ?? closing.last)?.id
        guard id != shownId else { return }
        shownId = id
        onChange?(id)
    }

    func picture(named name: String) -> UInt32? {
        guard name.hasPrefix("swipe:") else { return nil }
        return ([open] + closing).lazy.compactMap { $0?.icons.lazy.compactMap { $0 }.first { $0.name == name } }.first?.picture
    }

    func offset(_ e: Element) -> CGFloat {
        guard !isEmpty else { return 0 }
        let swipe = open?.element === e ? open : closing.first { $0.element === e }
        return swipe?.state.offset ?? 0
    }

    func beginView(_ e: Element, by dx: CGFloat) { view = (e, dx) }
    func move(by dx: CGFloat) { view?.distance += dx }

    @discardableResult
    func lift(cancelled: Bool = false) -> Bool {
        let wasHeld = held != nil || view != nil
        held = nil
        guard let (e, moved) = view else { return wasHeld }
        view = nil
        guard !cancelled, let hit = LoomViewSwipe.triggered(e, dx: moved) else { return wasHeld }
        perform(hit.action, e, [.int(hit.direction)])
        return wasHeld
    }

    @discardableResult
    func close() -> Bool {
        lift(cancelled: true) || closeRows?() == true
    }
}

#if LOOM_PORTABLE
extension RowSwipes {
    func refusals(dx: Double, dy: Double, precise: Bool) -> (late: Bool, leading: Bool, trailing: Bool) {
        guard precise, abs(dx) > abs(dy), !tracks else { return (false, false, false) }
        return (!mayBeginRow(dx: dx, dy: dy), allows?(1) == false, allows?(-1) == false)
    }

    func holds(_ row: LoomRustSwipe) -> Bool { known(row) != nil }

    func playIcons() { ([open] + closing).forEach { $0?.playIcons() } }
    func iconValues() -> [Value]? {
        guard let open, open.state.needsIcons else { return nil }
        return open.icons.map { icon in
            icon.map { .list([.string($0.name), .double(Double($0.size.width)), .double(Double($0.size.height)), .double(Double($0.offset)), .bool($0.isFlipped)]) } ?? .null
        }
    }
    func forgetRust() {
        if open?.state.isTracked == true {
            open?.stopIcons()
            open = nil
            held = nil
        }
        ([open] + closing).forEach { $0?.stopIcons() }
    }

    func take(_ rows: [LoomRustSwipe], held: LoomRustSwipe.Held?, element: (Int, Int32) -> Element?) {
        let old = ([open] + closing).compactMap { $0 }
        var active: RowSwipe?, others: [RowSwipe] = []
        for row in rows {
            guard let swipe = known(row) ?? element(row.id, row.node).flatMap({ make($0, row) }) else { continue }
            swipe.state = row
            if row.isOpen { active = swipe } else { others.append(swipe) }
        }
        for swipe in old where swipe !== active && !others.contains(where: { $0 === swipe }) { swipe.stopIcons() }
        closing = others
        if open !== active { open = active }
        self.held = held?.kind
    }

    private func make(_ e: Element, _ row: LoomRustSwipe) -> RowSwipe? {
        guard !row.buttons.isEmpty else { return nil }
        let icons = row.buttons.map { button in makeIcon?(button.id, button.color, button.iconSide) }
        return RowSwipe(e, row, icons: icons)
    }

    private func known(_ row: LoomRustSwipe) -> RowSwipe? {
        ([open] + closing).lazy.compactMap { $0 }.first { $0.state.id == row.id && !row.needsIcons && $0.element?.parent != nil }
    }
}
#endif
