#if os(macOS)
import AppKit
import CoreText
import Foundation
import LoomCore
import XCTest

final class MacSystemFontMetricsDiagnosticTests: XCTestCase {
    func testNativeSystemFontMetrics() {
        let host = ProcessInfo.processInfo
        let os = host.operatingSystemVersion
        let image = host.environment["ImageOS"] ?? ""
        let imageVersion = host.environment["ImageVersion"] ?? ""
        emit("host", ["macOS", "\(os.majorVersion).\(os.minorVersion).\(os.patchVersion)",
                      host.operatingSystemVersionString, image, imageVersion])
        emit("columns", [
            "size_pt", "weight", "ns_font_name", "ct_postscript_name", "ct_size_pt", "ct_units_per_em",
            "ns_ascender", "ns_descender_signed", "ns_leading", "ct_ascent", "ct_descent", "ct_leading",
            "loom_line_height", "loom_spacing", "loom_advance", "loom_baseline_0", "loom_baseline_1",
            "fixed_requested", "fixed_advance", "fixed_baseline_0", "fixed_baseline_1",
            "derived_field_caret_top_from_block_top", "derived_field_caret_height"
        ])

        let weights: [(String, LoomFontWeight)] = [
            ("regular", .regular), ("medium", .medium), ("semibold", .semibold), ("bold", .bold)
        ]
        let fixedHeight: CGFloat = 20
        for size in 10...28 {
            for (name, weight) in weights {
                let font = LoomFont.systemFont(ofSize: CGFloat(size), weight: weight)
                let native = font as NSFont
                let ascent = CTFontGetAscent(font)
                let descent = CTFontGetDescent(font)
                let height = LoomTextBaseline.lineHeight(font)
                let spacing = LoomTextBaseline.spacing(lineHeight: height)
                let grid = LoomLineGrid(font: font, height: height, spacing: spacing, fixedHeight: nil)
                let fixed = LoomLineGrid(font: font, height: height, spacing: spacing, fixedHeight: fixedHeight)
                let fieldControl = LoomLineGrid(height: height, spacing: spacing)

                emit("row", [
                    String(size), name, native.fontName, CTFontCopyPostScriptName(font) as String,
                    "\(CTFontGetSize(font))", "\(CTFontGetUnitsPerEm(font))",
                    "\(native.ascender)", "\(native.descender)", "\(native.leading)",
                    "\(ascent)", "\(descent)", "\(CTFontGetLeading(font))",
                    "\(grid.lineHeight)", "\(grid.spacing)", "\(grid.advance)", "\(grid.baseline(0))", "\(grid.baseline(1))",
                    "\(fixedHeight)", "\(fixed.advance)", "\(fixed.baseline(0))", "\(fixed.baseline(1))",
                    "\(fieldControl.baseline(0) - ascent)", "\(ascent + descent)"
                ])
            }
        }
        emit("end", [])
    }

    private func emit(_ kind: String, _ fields: [String]) {
        print((["LOOM1716_MAC_FONT_V1", kind] + fields).joined(separator: "\t"))
    }
}
#endif
