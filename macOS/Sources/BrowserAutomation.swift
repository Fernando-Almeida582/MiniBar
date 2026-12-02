import AppKit
import Foundation

struct BrowserTab: Codable, Equatable {
    let browser: String
    let window: Int
    let tab: Int
    let identity: String
}

private struct PageMedia: Decodable {
    let identity: String
    let title: String
    let artist: String
    let album: String
    let duration: Double
    let position: Double
    let playing: Bool
    let artwork: String
    let canSkip: Bool
}

struct ScriptableBrowser {
    let name: String
    let id: String
    var safari = false

    static let all = [
        Self(name: "Safari", id: "com.apple.Safari", safari: true),
        Self(name: "Safari Technology Preview", id: "com.apple.SafariTechnologyPreview", safari: true),
        Self(name: "Brave", id: "com.brave.Browser"),
        Self(name: "Chrome", id: "com.google.Chrome"),
        Self(name: "Edge", id: "com.microsoft.edgemac"),
        Self(name: "Chromium", id: "org.chromium.Chromium"),
        Self(name: "Arc", id: "company.thebrowser.Browser"),
        Self(name: "Vivaldi", id: "com.vivaldi.Vivaldi"),
        Self(name: "Opera", id: "com.operasoftware.Opera"),
        Self(name: "Opera GX", id: "com.operasoftware.OperaGX"),
    ]

    func evaluate(_ javaScript: String, in tab: String) -> String {
        let code = scriptLiteral(javaScript)
        return safari ? "do JavaScript \(code) in \(tab)" : "execute \(tab) javascript \(code)"
    }

    func scanScript(preferred: BrowserTab? = nil, preferPaused: Bool = false) -> String {
        let quickCheck: String
        if let preferred {
            quickCheck = """
                if \(preferred.window) ≤ count windows then
                    set preferredWindow to window \(preferred.window)
                    if \(preferred.tab) ≤ count tabs of preferredWindow then
                        set page to tab \(preferred.tab) of preferredWindow
                        set address to URL of page
                        if address is not missing value then
                            if address starts with "https:" or address starts with "http:" or address starts with "file:" then
                                set info to \(evaluate(pageMediaScript, in: "page"))
                                if info is not missing value and (info starts with "1" or (\(preferPaused) and info starts with "0")) then
                                    return {{\(preferred.window), \(preferred.tab), info}}
                                end if
                            end if
                        end if
                    end if
                end if
                """
        } else {
            quickCheck = ""
        }
        return """
        with timeout of 3 seconds
            tell application id "\(id)"
                \(quickCheck)
                set found to {}
                set inspected to 0
                repeat with w from 1 to count windows
                    set win to window w
                    repeat with t from 1 to count tabs of win
                        if inspected ≥ 30 then return found
                        set inspected to inspected + 1
                        set page to tab t of win
                        set address to URL of page
                        if address is not missing value then
                            if address starts with "https:" or address starts with "http:" or address starts with "file:" then
                                set info to \(evaluate(pageMediaScript, in: "page"))
                                if info is not missing value and info is not "" then
                                    set end of found to {w, t, info}
                                    if info starts with "1" then return found
                                end if
                            end if
                        end if
                    end repeat
                end repeat
                return found
            end tell
        end timeout
        """
    }

    func commandScript(_ action: String, at target: BrowserTab, position: Double) throws -> String {
        if action == "open" { return try openScript(at: target) }
        let data = try JSONEncoder().encode(target.identity)
        let identity = String(decoding: data, as: UTF8.self)
        let operation: String
        switch action {
        case "toggle": operation = "if (media.paused || media.ended) media.play().catch(() => {}); else media.pause();"
        case "seek":
            guard position.isFinite else { throw MediaError(message: "Posição inválida.") }
            operation = "media.currentTime = Math.min(media.duration, \(max(0, position)));"
        case "next", "previous":
            let selector = action == "next" ? ".ytp-next-button" : ".ytp-prev-button"
            operation = "if (!youtube) return ''; document.querySelector('\(selector)')?.click();"
        default: throw MediaError(message: "Comando indisponível.")
        }
        let javaScript = """
        (() => {
            \(pageMediaSelection)
            if (!media || mediaIdentity(media) !== \(identity)) return '';
            \(operation)
            return 'ok';
        })()
        """
        return """
        with timeout of 3 seconds
            tell application id "\(id)"
                set win to window \(target.window)
                set page to tab \(target.tab) of win
                set resultText to \(evaluate(javaScript, in: "page"))
                if resultText is not "ok" then return ""
                return resultText
            end tell
        end timeout
        """
    }

    private func openScript(at target: BrowserTab) throws -> String {
        let address = target.identity.components(separatedBy: "\n").first ?? ""
        guard let url = URL(string: address), ["https", "http", "file"].contains(url.scheme ?? "") else {
            throw MediaError(message: "O endereço da aba de mídia está indisponível.")
        }
        let focus = safari ? "set current tab of win to page" : "set active tab index of win to t"
        let restore = safari ? "set miniaturized of win to false" : "set minimized of win to false"
        return """
        with timeout of 3 seconds
            tell application id "\(id)"
                set expectedAddress to \(scriptLiteral(url.absoluteString))
                set windowCount to count windows
                set windowOrder to {}
                if \(target.window) ≤ windowCount then set end of windowOrder to \(target.window)
                repeat with w from 1 to windowCount
                    if w is not \(target.window) then set end of windowOrder to w as integer
                end repeat
                repeat with w in windowOrder
                    set win to window (w as integer)
                    set tabCount to count tabs of win
                    set tabOrder to {}
                    if w = \(target.window) and \(target.tab) ≤ tabCount then set end of tabOrder to \(target.tab)
                    repeat with tabNumber from 1 to tabCount
                        if w is not \(target.window) or tabNumber is not \(target.tab) then set end of tabOrder to tabNumber as integer
                    end repeat
                    repeat with tabNumber in tabOrder
                        set t to tabNumber as integer
                        set page to tab t of win
                        considering case
                            set matchesAddress to URL of page is expectedAddress
                        end considering
                        if matchesAddress then
                            \(focus)
                            try
                                \(restore)
                                set index of win to 1
                            end try
                            activate
                            return "ok"
                        end if
                    end repeat
                end repeat
                return ""
            end tell
        end timeout
        """
    }

    func tracks(preferred: BrowserTab?, preferPaused: Bool) throws -> [Track] {
        let result = try appleScript(scanScript(preferred: preferred, preferPaused: preferPaused))
        guard result.numberOfItems > 0 else { return [] }
        return (1...result.numberOfItems).compactMap { index in
            guard let entry = result.atIndex(index),
                  let w = entry.atIndex(1), let t = entry.atIndex(2),
                  let json = entry.atIndex(3)?.stringValue, json.utf8.count < 32_768,
                  let media = try? JSONDecoder().decode(PageMedia.self, from: Data(json.dropFirst().utf8))
            else { return nil }
            var track = Track(source: name, title: media.title, artist: media.artist,
                              album: media.album, duration: media.duration,
                              position: media.position, playing: media.playing, artwork: media.artwork)
            track.browserTab = BrowserTab(browser: id, window: Int(w.int32Value),
                                          tab: Int(t.int32Value), identity: media.identity)
            track.canSkip = media.canSkip
            return track
        }
    }
}

private let pageMediaSelection = """
const youtube = ['www.youtube.com', 'youtube.com', 'music.youtube.com', 'm.youtube.com'].includes(location.hostname);
const nodes = [...document.querySelectorAll('video, audio')].filter(m => m.readyState > 0 && m.currentSrc);
const active = m => !m.paused && !m.ended;
const media = nodes.find(m => active(m) && !m.muted && m.volume > 0)
    || nodes.find(active) || nodes.find(m => m.currentTime > 0) || nodes[0];
const mediaIdentity = m => location.href + '\\n' + m.currentSrc;
"""

private let pageMediaScript = """
(() => {
    \(pageMediaSelection)
    if (!media) return '';
    const metadata = navigator.mediaSession?.metadata;
    const artwork = metadata?.artwork?.find(a => a.src.startsWith('https:'))?.src || '';
    let fileName = '';
    if (location.protocol === 'file:') {
        try { fileName = decodeURIComponent(location.pathname.split('/').pop()); } catch (_) {}
    }
    return (active(media) ? "1" : "0") + JSON.stringify({
        identity: mediaIdentity(media),
        title: (metadata?.title || document.title || fileName || 'Mídia').slice(0, 400),
        artist: (metadata?.artist || '').slice(0, 400),
        album: (metadata?.album || '').slice(0, 400),
        duration: Number.isFinite(media.duration) ? media.duration : 0,
        position: Number.isFinite(media.currentTime) ? media.currentTime : 0,
        playing: active(media),
        artwork: artwork.slice(0, 2048),
        canSkip: youtube && !!document.querySelector('.ytp-next-button, .ytp-prev-button')
    });
})()
"""

func scriptLiteral(_ value: String) -> String {
    "\"" + value.replacingOccurrences(of: "\\", with: "\\\\")
        .replacingOccurrences(of: "\"", with: "\\\"")
        .replacingOccurrences(of: "\n", with: "\\n") + "\""
}

// The player dispatches every access to this instance onto its serial media queue.
final class BrowserAutomation: @unchecked Sendable {
    private var cache: [String: [Track]] = [:]
    private var nextScan: [String: Date] = [:]
    private var failures: [String: String] = [:]

    func poll(refreshing browserID: String?) -> ([Track], [String]) {
        let running = ScriptableBrowser.all.filter {
            !NSRunningApplication.runningApplications(withBundleIdentifier: $0.id).isEmpty
        }
        let ids = Set(running.map(\.id))
        cache = cache.filter { ids.contains($0.key) }
        nextScan = nextScan.filter { ids.contains($0.key) }
        failures = failures.filter { ids.contains($0.key) }
        let now = Date()
        let browserToScan = running.first(where: { $0.id == browserID }) ?? running
            .filter { nextScan[$0.id, default: .distantPast] <= now }
            .min { nextScan[$0.id, default: .distantPast] < nextScan[$1.id, default: .distantPast] }
        if let browser = browserToScan {
            do {
                let refreshing = browser.id == browserID
                let cached = cache[browser.id] ?? []
                let preferred = (cached.first(where: { $0.playing }) ?? (refreshing ? cached.first : nil))?.browserTab
                let tracks = try browser.tracks(preferred: preferred, preferPaused: refreshing)
                cache[browser.id] = tracks
                failures[browser.id] = nil
                let interval = tracks.contains(where: { $0.playing }) ? 0.5 : 1.0
                nextScan[browser.id] = Date().addingTimeInterval(interval)
            } catch {
                cache[browser.id] = nil
                failures[browser.id] = "\(browser.name): \(error.localizedDescription)"
                nextScan[browser.id] = Date().addingTimeInterval(15)
            }
        }
        return (running.flatMap { cache[$0.id] ?? [] }, running.compactMap { failures[$0.id] })
    }

    static func command(_ action: String, target: BrowserTab, position: Double) throws {
        guard let browser = ScriptableBrowser.all.first(where: { $0.id == target.browser }),
              !NSRunningApplication.runningApplications(withBundleIdentifier: browser.id).isEmpty
        else { throw MediaError(message: "O navegador foi fechado.") }
        let result = try appleScript(browser.commandScript(action, at: target, position: position))
        guard result.stringValue == "ok" else { throw MediaError(message: "A aba de mídia mudou.") }
    }
}
