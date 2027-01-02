// SPDX-License-Identifier: Apache-2.0
// Tries the built Mac app as a person would: presses its buttons through the Mac's accessibility features (what VoiceOver
// reads), types its shortcuts, and uses the Mac's own folder box. For a build machine, where nothing else is open.
//
//     swift app/mac/check.swift "path/to/OpenStage Access.app" <folder made by the samples example> <folder for pictures>

import AppKit
import ApplicationServices

let app = URL(fileURLWithPath: CommandLine.arguments[1]).standardizedFileURL
let samples = URL(fileURLWithPath: CommandLine.arguments[2]).standardizedFileURL
let out = URL(fileURLWithPath: CommandLine.arguments[3]).standardizedFileURL
let bundle = Bundle(url: app)!.bundleIdentifier!
let files = FileManager.default
try files.createDirectory(at: out, withIntermediateDirectories: true)

func say(_ s: String) { print(s); fflush(stdout) }

func run(_ tool: String, _ args: [String]) {
    let p = Process()
    p.executableURL = URL(fileURLWithPath: tool)
    p.arguments = args
    try? p.run()
    p.waitUntilExit()
}

func picture(_ name: String) { run("/usr/sbin/screencapture", ["-x", out.appendingPathComponent("\(name).png").path]) }

func fail(_ why: String) -> Never {
    picture("failed")
    say("::error::\(why)")
    tree().forEach { say("  \($0.role)  \($0.words.joined(separator: " | "))") }
    exit(1)
}

func until(_ what: String, seconds: Double = 30, _ done: () -> Bool) {
    let end = Date().addingTimeInterval(seconds)
    while !done() {
        if Date() > end { fail("Waited in vain: \(what)") }
        Thread.sleep(forTimeInterval: 0.4)
    }
}

// ---------------------------------------------------------------- the program

func program() -> NSRunningApplication? {
    RunLoop.current.run(until: Date().addingTimeInterval(0.05))
    return NSRunningApplication.runningApplications(withBundleIdentifier: bundle).first { !$0.isTerminated }
}

// ---------------------------------------------------------------- what it shows

struct Seen { let element: AXUIElement; let role: String; let words: [String] }

func get(_ e: AXUIElement, _ name: String) -> CFTypeRef? {
    var v: CFTypeRef?
    return AXUIElementCopyAttributeValue(e, name as CFString, &v) == .success ? v : nil
}

func tree() -> [Seen] {
    guard let p = program() else { return [] }
    var all: [Seen] = []
    func walk(_ e: AXUIElement, _ depth: Int) {
        let words = [kAXTitleAttribute, kAXDescriptionAttribute, kAXValueAttribute].compactMap { get(e, $0) as? String }.filter { !$0.isEmpty }
        all.append(Seen(element: e, role: get(e, kAXRoleAttribute) as? String ?? "", words: words))
        if depth < 60, all.count < 6000 { for c in get(e, kAXChildrenAttribute) as? [AXUIElement] ?? [] { walk(c, depth + 1) } }
    }
    for w in get(AXUIElementCreateApplication(p.processIdentifier), kAXWindowsAttribute) as? [AXUIElement] ?? [] { walk(w, 0) }
    return all
}

func shows(_ text: String) -> Bool { tree().contains { $0.words.contains { $0.contains(text) } } }

func press(_ name: String) {
    var found: Seen?
    until("a button \"\(name)\"") {
        found = tree().last { $0.role == "AXButton" && $0.words.contains { $0.hasPrefix(name) } }
        return found != nil
    }
    AXUIElementPerformAction(found!.element, kAXPressAction as CFString)
    Thread.sleep(forTimeInterval: 0.6)
}

// ---------------------------------------------------------------- the keyboard

func key(_ code: CGKeyCode, _ flags: CGEventFlags = []) {
    program()?.activate()
    Thread.sleep(forTimeInterval: 0.4)
    for down in [true, false] {
        let e = CGEvent(keyboardEventSource: nil, virtualKey: code, keyDown: down)!
        e.flags = flags
        e.post(tap: .cghidEventTap)
    }
    Thread.sleep(forTimeInterval: 0.6)
}

func type(_ text: String) {
    for c in text {
        for down in [true, false] {
            let e = CGEvent(keyboardEventSource: nil, virtualKey: 0, keyDown: down)!
            // Without this, a Command key pressed just before would still count as down.
            e.flags = []
            e.keyboardSetUnicodeString(stringLength: String(c).utf16.count, unicodeString: Array(String(c).utf16))
            e.post(tap: .cghidEventTap)
        }
        Thread.sleep(forTimeInterval: 0.03)
    }
}

let (S, G, Q, R, O, enter): (CGKeyCode, CGKeyCode, CGKeyCode, CGKeyCode, CGKeyCode, CGKeyCode) = (1, 5, 12, 15, 31, 36)

// ---------------------------------------------------------------- the check

if !AXIsProcessTrusted() { say("::warning::macOS may refuse to let this check press buttons here.") }

func contents() throws -> [String: Data] {
    var all: [String: Data] = [:]
    for name in try files.contentsOfDirectory(atPath: samples.path) where name.contains(".") { all[name] = try Data(contentsOf: samples.appendingPathComponent(name)) }
    return all
}
let before = try contents()

run("/usr/bin/open", ["-a", app.path])
until("the first screen") { shows("You can also drop files or folders on this window.") }
picture("1-start")

key(O, [.maskCommand, .maskShift])
until("the box about checking a folder") { shows("Reports to save in the folder") }
press("Choose the folder")
Thread.sleep(forTimeInterval: 3)
// The Mac's own box: Command, Shift and G asks for a folder by name.
key(G, [.maskCommand, .maskShift])
type(samples.path)
Thread.sleep(forTimeInterval: 1)
picture("2-folder-box")
key(enter)
Thread.sleep(forTimeInterval: 2)
key(enter)
until("the end of the folder", seconds: 60) { shows("The folder is done") }
if !shows("only on Windows") { fail("The old .doc file was not explained.") }
picture("3-folder-done")
let reports = (try? files.contentsOfDirectory(atPath: samples.appendingPathComponent("Accessibility reports").path)) ?? []
if !reports.contains(where: { $0.hasSuffix(".html") }) || !reports.contains(where: { $0.hasSuffix(".csv") }) { fail("The reports were not saved: \(reports)") }
say("A folder was checked from the Mac's own box. Reports: \(reports.sorted())")
press("See the files")

press("Accept all 3 suggestions")
press("Accept all 3")
until("the accepted repairs") { shows("Will be repaired") }
picture("4-accepted")

key(Q, .maskCommand)
until("the question about answers that are not saved") { shows("Close without saving?") }
picture("5-quit-asks")
press("Stay here")
say("Cmd+Q asked about answers that are not saved.")

key(S, .maskCommand)
until("the question about words that are missing") { shows("Save without your words?") }
press("Save anyway")
until("the repaired copy") { shows("The original was not changed.") }
picture("6-saved")
let after = try contents()
let added = Set(after.keys).subtracting(before.keys)
// A Mac may keep the é of a name as two characters; Swift counts both ways as the same.
if added != ["A syllabus \u{e9} - accessible.docx"] { fail("The new files are \(added).") }
for (name, bytes) in before where after[name] != bytes { fail("\(name) was changed.") }
say("Cmd+S saved a repaired copy beside the original, and no original changed.")

key(R, .maskCommand)
until("the second check") { shows("was checked again") }
say("Cmd+R checked the file again.")

// Checking again keeps the answers, and they are in the copy, so nothing is left to ask about.
key(Q, .maskCommand)
until("the end of the program") { program() == nil }
say("Cmd+Q ended the program.")
