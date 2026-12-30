import Foundation
import LoomBridge

package struct LoomRustSwipe {
    package enum Kind: Int { case row, drag, view }

    package struct Held {
        package let kind: Kind

        init?(_ value: Value) {
            guard case let .list(items) = value, items.count == 5, case let .int(code) = items[0], let kind = Kind(rawValue: code) else { return nil }
            self.kind = kind
        }
    }

    package struct Button {
        package let id: String, color: LoomColor, iconSide: CGFloat, plays: Bool

        init?(_ value: Value) {
            guard case let .list(items) = value, items.count == 4, let rgba = items[1].asList, rgba.count == 4,
                  let side = items[2].asDouble else { return nil }
            let components = rgba.compactMap(\.asDouble)
            guard components.count == 4 else { return nil }
            self.id = items[0].text
            color = .loomSRGB(red: components[0], green: components[1], blue: components[2], alpha: components[3])
            (iconSide, plays) = (CGFloat(side), items[3].isTruthy)
        }
    }

    package struct Call {
        private static let reportShape = LoomShape.of(sorted: ["phase", "progress", "translation", "velocity"])
        package let id: Int, node: Int32, argument: Value

        package init?(_ value: Value) {
            guard case let .list(items) = value, items.count == 3, case let .int(id) = items[0], case let .int(node) = items[1] else { return nil }
            (self.id, self.node) = (id, Int32(truncatingIfNeeded: node))
            if case let .list(report) = items[2] { argument = .record(LoomRecord(shape: Self.reportShape, values: report)) } else { argument = items[2] }
        }
    }

    package let id: Int, node: Int32, isOpen: Bool, isTracked: Bool, offset: CGFloat, buttons: [Button], needsIcons: Bool

    init?(_ value: Value) {
        guard case let .list(items) = value, items.count == 7, case let .int(id) = items[0], case let .int(node) = items[1],
              let offset = items[4].asDouble, let rows = items[5].asList else { return nil }
        self.id = id
        self.node = Int32(truncatingIfNeeded: node)
        (isOpen, isTracked, self.offset) = (items[2].isTruthy, items[3].isTruthy, CGFloat(offset))
        buttons = rows.compactMap(Button.init)
        needsIcons = items[6].isTruthy
    }

    package static func read(_ values: [Value]) -> (rows: [LoomRustSwipe], held: Held?, calls: [Call])? {
        guard values.count == 3, case let .list(rows) = values[0], case let .list(calls) = values[2] else { return nil }
        return (rows.compactMap(LoomRustSwipe.init), Held(values[1]), calls.compactMap(Call.init))
    }
}
