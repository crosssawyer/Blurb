#!/usr/bin/env swift
// Programmatically renders Blurb's 1024x1024 macOS HIG squircle App Icon ("Drop Blurb" — MacBook notch + sculpted warm-bone chat blurb).
import AppKit
import CoreGraphics
import Foundation

guard CommandLine.arguments.count >= 2 else {
    fputs("Usage: generate_icon.swift <output-1024.png>\n", stderr)
    exit(1)
}

let outPath = CommandLine.arguments[1]
let size = 1024
let cs = CGColorSpaceCreateDeviceRGB()

func rgba(_ r: CGFloat, _ g: CGFloat, _ b: CGFloat, _ a: CGFloat = 1.0) -> CGColor {
    CGColor(red: r, green: g, blue: b, alpha: a)
}

guard let ctx = CGContext(
    data: nil,
    width: size,
    height: size,
    bitsPerComponent: 8,
    bytesPerRow: size * 4,
    space: cs,
    bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
) else {
    fputs("Failed to create CGContext\n", stderr)
    exit(1)
}

ctx.clear(CGRect(x: 0, y: 0, width: size, height: size))

// Apple HIG macOS icon grid: 824x824 anodized darkline squircle centered in 1024x1024 canvas
let iconRect = CGRect(x: 100, y: 100, width: 824, height: 824)
let cr: CGFloat = 186
let squircle = CGPath(roundedRect: iconRect, cornerWidth: cr, cornerHeight: cr, transform: nil)

// Grounded outer elevation shadow
ctx.saveGState()
ctx.setShadow(offset: CGSize(width: 0, height: -22), blur: 38, color: rgba(0, 0, 0, 0.44))
ctx.addPath(squircle)
ctx.setFillColor(rgba(0.08, 0.08, 0.09, 1.0))
ctx.fillPath()
ctx.restoreGState()

// Clip everything inside the anodized obsidian squircle
ctx.saveGState()
ctx.addPath(squircle)
ctx.clip()

// Anodized graphite vertical gradient
let bgGrad = CGGradient(
    colorsSpace: cs,
    colors: [rgba(0.17, 0.17, 0.185), rgba(0.082, 0.082, 0.090)] as CFArray,
    locations: [0.0, 1.0]
)!
ctx.drawLinearGradient(
    bgGrad,
    start: CGPoint(x: 512, y: iconRect.maxY),
    end: CGPoint(x: 512, y: iconRect.minY),
    options: []
)

// Soft overhead studio key-light
let sheen = CGGradient(
    colorsSpace: cs,
    colors: [rgba(1, 1, 1, 0.085), rgba(1, 1, 1, 0.0)] as CFArray,
    locations: [0.0, 1.0]
)!
ctx.drawRadialGradient(
    sheen,
    startCenter: CGPoint(x: 512, y: iconRect.maxY - 20),
    startRadius: 0,
    endCenter: CGPoint(x: 512, y: iconRect.maxY - 120),
    endRadius: 600,
    options: [.drawsBeforeStartLocation]
)

// Precision darkline hairline ruling
ctx.setStrokeColor(rgba(1, 1, 1, 0.028))
ctx.setLineWidth(2.0)
for step in stride(from: 180.0, through: 860.0, by: 64.0) {
    ctx.move(to: CGPoint(x: iconRect.minX, y: step))
    ctx.addLine(to: CGPoint(x: iconRect.maxX, y: step))
}
ctx.strokePath()

// Machined inner chamfer rim & dark inner well
let innerRim = CGPath(roundedRect: iconRect.insetBy(dx: 4, dy: 4), cornerWidth: cr - 4, cornerHeight: cr - 4, transform: nil)
ctx.addPath(innerRim)
ctx.setLineWidth(5.0)
ctx.setStrokeColor(rgba(1, 1, 1, 0.13))
ctx.strokePath()

let innerWell = CGPath(roundedRect: iconRect.insetBy(dx: 10, dy: 10), cornerWidth: cr - 10, cornerHeight: cr - 10, transform: nil)
ctx.addPath(innerWell)
ctx.setLineWidth(3.0)
ctx.setStrokeColor(rgba(0, 0, 0, 0.45))
ctx.strokePath()

// Pitch-black MacBook hardware notch fused cleanly to the top edge with concave bezel ears
let notchW: CGFloat = 340
let notchH: CGFloat = 68
let notchX = 512 - notchW / 2
let notchY = iconRect.maxY - notchH
let notchPath = CGMutablePath()
notchPath.move(to: CGPoint(x: notchX - 36, y: iconRect.maxY))
notchPath.addQuadCurve(to: CGPoint(x: notchX, y: iconRect.maxY - 36), control: CGPoint(x: notchX, y: iconRect.maxY))
notchPath.addLine(to: CGPoint(x: notchX, y: notchY + 26))
notchPath.addQuadCurve(to: CGPoint(x: notchX + 26, y: notchY), control: CGPoint(x: notchX, y: notchY))
notchPath.addLine(to: CGPoint(x: notchX + notchW - 26, y: notchY))
notchPath.addQuadCurve(to: CGPoint(x: notchX + notchW, y: notchY + 26), control: CGPoint(x: notchX + notchW, y: notchY))
notchPath.addLine(to: CGPoint(x: notchX + notchW, y: iconRect.maxY - 36))
notchPath.addQuadCurve(to: CGPoint(x: notchX + notchW + 36, y: iconRect.maxY), control: CGPoint(x: notchX + notchW, y: iconRect.maxY))
notchPath.closeSubpath()

ctx.addPath(notchPath)
ctx.setFillColor(rgba(0.02, 0.02, 0.025, 1.0))
ctx.fillPath()

// Subtle downward warm terracotta drop glow from beneath the notch
let beam = CGGradient(
    colorsSpace: cs,
    colors: [rgba(0.82, 0.42, 0.24, 0.22), rgba(0.82, 0.42, 0.24, 0.0)] as CFArray,
    locations: [0.0, 1.0]
)!
ctx.drawRadialGradient(
    beam,
    startCenter: CGPoint(x: 512, y: notchY - 12),
    startRadius: 0,
    endCenter: CGPoint(x: 512, y: 520),
    endRadius: 340,
    options: [.drawsBeforeStartLocation]
)

// Subtle terracotta motion drop ticks between notch and chat blurb
ctx.setFillColor(rgba(0.84, 0.45, 0.27, 0.72))
let tick1 = CGPath(roundedRect: CGRect(x: 472, y: 782, width: 80, height: 10), cornerWidth: 5, cornerHeight: 5, transform: nil)
ctx.addPath(tick1)
ctx.fillPath()
ctx.setFillColor(rgba(0.84, 0.45, 0.27, 0.34))
let tick2 = CGPath(roundedRect: CGRect(x: 490, y: 808, width: 44, height: 8), cornerWidth: 4, cornerHeight: 4, transform: nil)
ctx.addPath(tick2)
ctx.fillPath()

// Sculpted warm-bone chat blurb card dropping cleanly into center
func chatBlurbPath(rect: CGRect, radius r: CGFloat, tailW: CGFloat, tailH: CGFloat) -> CGPath {
    let p = CGMutablePath()
    let x0 = rect.minX, x1 = rect.maxX
    let y0 = rect.minY, y1 = rect.maxY
    let tailStart = x0 + r + 26

    p.move(to: CGPoint(x: x0 + r, y: y1))
    p.addLine(to: CGPoint(x: x1 - r, y: y1))
    p.addQuadCurve(to: CGPoint(x: x1, y: y1 - r), control: CGPoint(x: x1, y: y1))
    p.addLine(to: CGPoint(x: x1, y: y0 + r))
    p.addQuadCurve(to: CGPoint(x: x1 - r, y: y0), control: CGPoint(x: x1, y: y0))
    p.addLine(to: CGPoint(x: tailStart + tailW, y: y0))
    p.addCurve(
        to: CGPoint(x: tailStart - 16, y: y0 - tailH),
        control1: CGPoint(x: tailStart + tailW * 0.45, y: y0 - tailH * 0.65),
        control2: CGPoint(x: tailStart + 6, y: y0 - tailH)
    )
    p.addQuadCurve(
        to: CGPoint(x: tailStart - 10, y: y0 + 2),
        control: CGPoint(x: tailStart - 28, y: y0 - tailH * 0.20)
    )
    p.addLine(to: CGPoint(x: x0 + r, y: y0))
    p.addQuadCurve(to: CGPoint(x: x0, y: y0 + r), control: CGPoint(x: x0, y: y0))
    p.addLine(to: CGPoint(x: x0, y: y1 - r))
    p.addQuadCurve(to: CGPoint(x: x0 + r, y: y1), control: CGPoint(x: x0, y: y1))
    p.closeSubpath()
    return p
}

let blurbRect = CGRect(x: 244, y: 318, width: 536, height: 396)
let blurbPath = chatBlurbPath(rect: blurbRect, radius: 92, tailW: 108, tailH: 92)

ctx.saveGState()
ctx.setShadow(offset: CGSize(width: 0, height: -26), blur: 44, color: rgba(0, 0, 0, 0.62))
ctx.addPath(blurbPath)
ctx.setFillColor(rgba(0.95, 0.93, 0.90, 1.0))
ctx.fillPath()
ctx.restoreGState()

// Subtle top-lit warm-bone gradient + internal capture pill & blurb lines
ctx.saveGState()
ctx.addPath(blurbPath)
ctx.clip()

let cardGrad = CGGradient(
    colorsSpace: cs,
    colors: [rgba(0.97, 0.96, 0.94, 1.0), rgba(0.86, 0.84, 0.81, 1.0)] as CFArray,
    locations: [0.0, 1.0]
)!
ctx.drawLinearGradient(
    cardGrad,
    start: CGPoint(x: 512, y: blurbRect.maxY),
    end: CGPoint(x: 512, y: blurbRect.minY - 92),
    options: []
)

// Matte terracotta accent pill (top-left)
let accentPill = CGPath(roundedRect: CGRect(x: 318, y: 540, width: 164, height: 64), cornerWidth: 32, cornerHeight: 32, transform: nil)
ctx.saveGState()
ctx.addPath(accentPill)
ctx.clip()
let oGrad = CGGradient(colorsSpace: cs, colors: [rgba(0.84, 0.45, 0.27), rgba(0.71, 0.34, 0.18)] as CFArray, locations: [0, 1])!
ctx.drawLinearGradient(oGrad, start: CGPoint(x: 400, y: 604), end: CGPoint(x: 400, y: 540), options: [])
ctx.restoreGState()

// Machined blurb text bars
let line1 = CGPath(roundedRect: CGRect(x: 512, y: 550, width: 194, height: 44), cornerWidth: 22, cornerHeight: 22, transform: nil)
ctx.addPath(line1)
ctx.setFillColor(rgba(0.16, 0.16, 0.18, 0.92))
ctx.fillPath()

let line2 = CGPath(roundedRect: CGRect(x: 318, y: 432, width: 326, height: 44), cornerWidth: 22, cornerHeight: 22, transform: nil)
ctx.addPath(line2)
ctx.setFillColor(rgba(0.16, 0.16, 0.18, 0.32))
ctx.fillPath()

ctx.restoreGState()
ctx.restoreGState()

guard let cgImage = ctx.makeImage() else {
    fputs("Failed to make CGImage\n", stderr)
    exit(1)
}

let rep = NSBitmapImageRep(cgImage: cgImage)
guard let pngData = rep.representation(using: .png, properties: [:]) else {
    fputs("Failed to encode PNG\n", stderr)
    exit(1)
}

do {
    try pngData.write(to: URL(fileURLWithPath: outPath))
} catch {
    fputs("Failed to write \(outPath): \(error)\n", stderr)
    exit(1)
}
