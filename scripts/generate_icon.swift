#!/usr/bin/env swift
// Renders a crisp 1024x1024 macOS HIG squircle App Icon for Blurb (matte charcoal + matte orange aperture).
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

let rect = CGRect(x: 0, y: 0, width: size, height: size)
ctx.clear(rect)

// Apple HIG macOS icon grid: 824x824 squircle centered in 1024x1024 canvas
let iconRect = CGRect(x: 100, y: 100, width: 824, height: 824)
let cornerRadius: CGFloat = 186
let squircle = CGPath(roundedRect: iconRect, cornerWidth: cornerRadius, cornerHeight: cornerRadius, transform: nil)

// Soft outer contact/ambient shadow
ctx.saveGState()
ctx.setShadow(
    offset: CGSize(width: 0, height: -20),
    blur: 36,
    color: CGColor(red: 0, green: 0, blue: 0, alpha: 0.42)
)
ctx.addPath(squircle)
ctx.setFillColor(CGColor(red: 0.10, green: 0.10, blue: 0.11, alpha: 1.0))
ctx.fillPath()
ctx.restoreGState()

// Clip to squircle for body gradient + matte texture + inner rim
ctx.saveGState()
ctx.addPath(squircle)
ctx.clip()

// Vertical matte anodized charcoal gradient (top-lit)
let bgColors = [
    CGColor(red: 0.165, green: 0.165, blue: 0.175, alpha: 1.0),
    CGColor(red: 0.095, green: 0.095, blue: 0.102, alpha: 1.0),
] as CFArray
if let bgGrad = CGGradient(colorsSpace: cs, colors: bgColors, locations: [0.0, 1.0]) {
    ctx.drawLinearGradient(
        bgGrad,
        start: CGPoint(x: 512, y: iconRect.maxY),
        end: CGPoint(x: 512, y: iconRect.minY),
        options: []
    )
}

// Subtle overhead radial sheen
let sheenColors = [
    CGColor(red: 1.0, green: 1.0, blue: 1.0, alpha: 0.07),
    CGColor(red: 1.0, green: 1.0, blue: 1.0, alpha: 0.0),
] as CFArray
if let sheen = CGGradient(colorsSpace: cs, colors: sheenColors, locations: [0.0, 1.0]) {
    ctx.drawRadialGradient(
        sheen,
        startCenter: CGPoint(x: 512, y: iconRect.maxY - 40),
        startRadius: 0,
        endCenter: CGPoint(x: 512, y: iconRect.maxY - 140),
        endRadius: 560,
        options: [.drawsBeforeStartLocation]
    )
}

// Precision inner bezel rim
ctx.setLineWidth(6.0)
ctx.addPath(CGPath(
    roundedRect: iconRect.insetBy(dx: 3, dy: 3),
    cornerWidth: cornerRadius - 3,
    cornerHeight: cornerRadius - 3,
    transform: nil
))
ctx.setStrokeColor(CGColor(red: 1.0, green: 1.0, blue: 1.0, alpha: 0.12))
ctx.strokePath()

// Subtle recessed camera viewfinder frame (off-white machined aluminum stroke)
let frameRect = CGRect(x: 248, y: 288, width: 528, height: 448)
let framePath = CGPath(roundedRect: frameRect, cornerWidth: 74, cornerHeight: 74, transform: nil)

ctx.saveGState()
ctx.setShadow(
    offset: CGSize(width: 0, height: -8),
    blur: 18,
    color: CGColor(red: 0, green: 0, blue: 0, alpha: 0.55)
)
ctx.addPath(framePath)
ctx.setFillColor(CGColor(red: 0.075, green: 0.075, blue: 0.082, alpha: 1.0))
ctx.fillPath()
ctx.restoreGState()

ctx.addPath(framePath)
ctx.setLineWidth(28.0)
ctx.setStrokeColor(CGColor(red: 0.93, green: 0.92, blue: 0.90, alpha: 0.92))
ctx.strokePath()

// Matte terracotta/orange aperture ring in the center (signature Blurb accent)
let lensRadius: CGFloat = 114
let lensRect = CGRect(
    x: 512 - lensRadius,
    y: 512 - lensRadius,
    width: lensRadius * 2,
    height: lensRadius * 2
)

ctx.saveGState()
ctx.setShadow(
    offset: CGSize(width: 0, height: -10),
    blur: 24,
    color: CGColor(red: 0.80, green: 0.39, blue: 0.22, alpha: 0.40)
)
ctx.addEllipse(in: lensRect)
ctx.setFillColor(CGColor(red: 0.808, green: 0.416, blue: 0.243, alpha: 1.0))
ctx.fillPath()
ctx.restoreGState()

// Matte orange top-lit gradient inside the lens disc
ctx.saveGState()
ctx.addEllipse(in: lensRect)
ctx.clip()
let orangeColors = [
    CGColor(red: 0.84, green: 0.45, blue: 0.27, alpha: 1.0),
    CGColor(red: 0.72, green: 0.34, blue: 0.18, alpha: 1.0),
] as CFArray
if let oGrad = CGGradient(colorsSpace: cs, colors: orangeColors, locations: [0.0, 1.0]) {
    ctx.drawLinearGradient(
        oGrad,
        start: CGPoint(x: 512, y: lensRect.maxY),
        end: CGPoint(x: 512, y: lensRect.minY),
        options: []
    )
}
ctx.restoreGState()

// Crisp inner dark pupil cutout so it reads unmistakably as a precision viewfinder/lens
let pupilRadius: CGFloat = 46
let pupilRect = CGRect(
    x: 512 - pupilRadius,
    y: 512 - pupilRadius,
    width: pupilRadius * 2,
    height: pupilRadius * 2
)
ctx.addEllipse(in: pupilRect)
ctx.setFillColor(CGColor(red: 0.085, green: 0.085, blue: 0.092, alpha: 1.0))
ctx.fillPath()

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
