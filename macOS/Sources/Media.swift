import AppKit
import Foundation
import CryptoKit

struct Track:Equatable,Codable {
    var source="";var title="";var artist="";var album="";var duration:Double=0;var position:Double=0;var playing=false;var artwork="";var tabID:Int?;var updated:Double=0
    var key:String{source+"|"+title+"|"+artist+"|"+album}
    var localKey:String{SHA256.hash(data:Data((title+"|"+artist).utf8)).map{String(format:"%02x",$0)}.joined()}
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
func appID(_ source:String)->String {source=="Spotify" ? "com.spotify.client":"com.apple.Music"}
func nativeTrack(_ source:String)throws -> Track? {
    let id=appID(source);guard NSRunningApplication.runningApplications(withBundleIdentifier:id).count>0 else{return nil}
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
struct Battery:Identifiable {var name:String;var percent:Int;var id:String{name}}
func batteries()throws->[Battery] {
    let process=Process();process.executableURL=URL(fileURLWithPath:"/usr/sbin/ioreg");process.arguments=["-a","-r","-l","-c","IOHIDDevice"]
    let pipe=Pipe();process.standardOutput=pipe;process.standardError=FileHandle.nullDevice;try process.run();let data=pipe.fileHandleForReading.readDataToEndOfFile();process.waitUntilExit()
    guard process.terminationStatus==0 else{throw MediaError(message:"Bateria indisponível.")}
    let root=try PropertyListSerialization.propertyList(from:data,options:[],format:nil);var result=[Battery]()
    func walk(_ value:Any){if let array=value as? [Any]{array.forEach{walk($0)}}else if let row=value as? [String:Any]{
        let raw=(row["BatteryPercent"] as? NSNumber) ?? (row["BatteryLevel"] as? NSNumber)
        if let raw,(0...100).contains(raw.intValue){let name=(row["Product"] as? String) ?? (row["DeviceName"] as? String) ?? (row["IORegistryEntryName"] as? String) ?? "Dispositivo";if !result.contains(where:{$0.name==name}){result.append(Battery(name:name,percent:raw.intValue))}}
        if let children=row["IORegistryEntryChildren"]{walk(children)}
    }};walk(root);return result
}
struct BrowserCommand:Codable {var id:String=UUID().uuidString;var action:String;var position:Double=0;var tabID:Int?}
func browserTrack()->Track? {
    guard let data=try? Data(contentsOf:support.appendingPathComponent("browser.json")),let track=try? JSONDecoder().decode(Track.self,from:data),Date().timeIntervalSince1970-track.updated<5 else{return nil};return track
}
func commandBrowser(_ command:String,_ track:Track,_ position:Double=0)throws {
    try prepareFolder();let data=try JSONEncoder().encode(BrowserCommand(action:command,position:position,tabID:track.tabID));try data.write(to:support.appendingPathComponent("command.json"),options:.atomic)
}
