import AppKit
import Foundation
import CryptoKit

struct Track:Equatable,Codable {
    var source="";var title="";var artist="";var album="";var duration:Double=0;var position:Double=0;var playing=false;var artwork="";var tabID:Int?;var updated:Double=0
    var browserTab: BrowserTab?
    var canSkip: Bool?
    var key:String{source+"|"+title+"|"+artist+"|"+album+"|"+(browserTab?.identity ?? "")}
    var localKey:String{SHA256.hash(data:Data((title+"|"+artist).utf8)).map{String(format:"%02x",$0)}.joined()}
}
func selectMedia(_ candidates: [Track], current: Track, preferredApp: String?) -> Track {
    let sameSession: (Track) -> Bool = { candidate in
        guard candidate.source == current.source else { return false }
        if let tab = current.browserTab {
            return candidate.browserTab?.browser == tab.browser && candidate.browserTab?.identity == tab.identity
        }
        if current.source == "Browser" { return candidate.tabID == current.tabID }
        return true
    }
    let retained = candidates.first(where: sameSession)
    let preferred = preferredApp.flatMap { id in
        candidates.first {
            $0.browserTab?.browser == id || (nativeSources.contains($0.source) && appID($0.source) == id)
        }
    }
    if let preferred, preferred.playing { return preferred }
    if let retained, retained.playing { return retained }
    return candidates.first(where: \.playing) ?? preferred ?? retained ?? candidates.first ?? Track()
}

struct LyricLine:Equatable {var time:Double;var text:String}
func parseLRC(_ text:String)->[LyricLine] {
    let regex=try! NSRegularExpression(pattern:#"\[(\d+):(\d+(?:\.\d+)?)\]"#)
    let offsetRegex=try! NSRegularExpression(pattern:#"\[offset:([+-]?\d+)\]"#)
    let ns=text as NSString;var offset:Double=0
    if let match=offsetRegex.firstMatch(in:text,range:NSRange(location:0,length:ns.length)){offset=(Double(ns.substring(with:match.range(at:1))) ?? 0)/1000}
    var lines=[LyricLine]()
    for line in text.components(separatedBy:.newlines){let n=line as NSString;let matches=regex.matches(in:line,range:NSRange(location:0,length:n.length));guard let last=matches.last else{continue}
        let words=n.substring(from:last.range.upperBound).trimmingCharacters(in:.whitespaces)
        for m in matches{let time=(Double(n.substring(with:m.range(at:1))) ?? 0)*60+(Double(n.substring(with:m.range(at:2))) ?? 0)-offset;lines.append(LyricLine(time:max(0,time),text:words))}
    };return lines.sorted{$0.time<$1.time}
}
let support=FileManager.default.urls(for:.applicationSupportDirectory,in:.userDomainMask)[0].appendingPathComponent("MiniBar")
func prepareFolder()throws {try FileManager.default.createDirectory(at:support,withIntermediateDirectories:true,attributes:[.posixPermissions:0o700])}
struct MediaError:LocalizedError{let message:String;var errorDescription:String?{message}}
func appleScript(_ source:String)throws->NSAppleEventDescriptor {
    var error:NSDictionary?;guard let script=NSAppleScript(source:source)else{throw MediaError(message:"Script de mídia inválido.")}
    let result=script.executeAndReturnError(&error);if let error{throw MediaError(message:error[NSAppleScript.errorMessage] as? String ?? "Autorize o MiniBar em Privacidade e Segurança → Automação.")};return result
}
let nativeSources = ["Spotify", "Music", "QuickTime Player", "VLC"]

func appID(_ source: String) -> String {
    switch source {
    case "Spotify": return "com.spotify.client"
    case "QuickTime Player": return "com.apple.QuickTimePlayerX"
    case "VLC": return "org.videolan.vlc"
    default: return "com.apple.Music"
    }
}
func nativeTrack(_ source:String)throws -> Track? {
    let id=appID(source);guard NSRunningApplication.runningApplications(withBundleIdentifier:id).count>0 else{return nil}
    if source == "QuickTime Player" || source == "VLC" {
        let query = source == "QuickTime Player"
            ? "if not (exists front document) then return {}\n tell front document to return {name, duration, current time, playing}"
            : "return {name of current item, duration of current item, current time, playing}"
        let result = try appleScript("tell application id \"\(id)\"\n\(query)\nend tell")
        guard result.numberOfItems == 4, let title = result.atIndex(1)?.stringValue, !title.isEmpty else { return nil }
        return Track(source: source, title: title,
                     duration: max(0, result.atIndex(2)?.doubleValue ?? 0),
                     position: max(0, result.atIndex(3)?.doubleValue ?? 0),
                     playing: result.atIndex(4)?.booleanValue ?? false,
                     canSkip: source == "VLC")
    }
    let script="""
    tell application id "\(id)"
      if player state is stopped then return {}
      set t to current track
      return {name of t, artist of t, album of t, duration of t, player position, (player state is playing)}
    end tell
    """
    let result=try appleScript(script);guard result.numberOfItems>=6 else{return nil}
    var track=Track(source:source,title:result.atIndex(1)?.stringValue ?? "",artist:result.atIndex(2)?.stringValue ?? "",album:result.atIndex(3)?.stringValue ?? "",duration:result.atIndex(4)?.doubleValue ?? 0,position:result.atIndex(5)?.doubleValue ?? 0,playing:result.atIndex(6)?.booleanValue ?? false)
    if source=="Spotify"{track.duration/=1000}
    return track
}
func commandNative(_ source:String,_ command:String,_ position:Double=0)throws {
    let id=appID(source);guard !NSRunningApplication.runningApplications(withBundleIdentifier:id).isEmpty else{throw MediaError(message:"Abra \(source) para controlar a reprodução.")}
    guard position.isFinite else { throw MediaError(message: "Posição inválida.") }
    if source == "QuickTime Player" || source == "VLC" {
        let action: String
        switch (source, command) {
        case (_, "open"): action = "activate"
        case ("VLC", "toggle"): action = "play"
        case ("VLC", "next"): action = "next"
        case ("VLC", "previous"): action = "previous"
        case ("VLC", "seek"): action = "set current time to \(Int(max(0, min(position, Double(Int32.max)))))"
        case (_, "toggle"):
            action = "tell front document\nif playing then\npause\nelse\nplay\nend if\nend tell"
        case (_, "seek"): action = "set current time of front document to \(max(0, position))"
        default: return
        }
        _ = try appleScript("tell application id \"\(id)\"\n\(action)\nend tell")
        return
    }
    let action:String
    switch command{case "toggle":action="playpause";case "next":action="next track";case "previous":action="previous track";case "seek":action="set player position to \(max(0,position))";case "open":action="activate";default:return}
    _ = try appleScript("tell application id \"\(id)\" to \(action)")
}
func nativeArtwork(_ source:String)throws->NSImage? {
    if source=="Spotify"{
        let descriptor=try appleScript("tell application id \"com.spotify.client\" to return artwork url of current track")
        guard let value=descriptor.stringValue,let url=URL(string:value),url.scheme=="https" else{return nil}
        return NSImage(contentsOf:url)
    }
    let descriptor=try appleScript("tell application id \"com.apple.Music\" to return raw data of artwork 1 of current track")
    return NSImage(data:descriptor.data)
}
struct BrowserCommand:Codable {var id:String=UUID().uuidString;var action:String;var position:Double=0;var tabID:Int?}
func browserTrack()->Track? {
    guard let data=try? Data(contentsOf:support.appendingPathComponent("browser.json")),let track=try? JSONDecoder().decode(Track.self,from:data),Date().timeIntervalSince1970-track.updated<5 else{return nil};return track
}
func commandBrowser(_ command:String,_ track:Track,_ position:Double=0)throws {
    try prepareFolder();let data=try JSONEncoder().encode(BrowserCommand(action:command,position:position,tabID:track.tabID));try data.write(to:support.appendingPathComponent("command.json"),options:.atomic)
}
