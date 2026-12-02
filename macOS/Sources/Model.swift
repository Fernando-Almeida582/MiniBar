import SwiftUI
import AppKit
import ServiceManagement

@MainActor final class Player:ObservableObject {
    @Published var track=Track()
    @Published var artwork:NSImage? { didSet { adaptiveColor = artworkColor(artwork) } }
    private(set) var adaptiveColor = rgb(0x1B222C)
    @Published var lines=[LyricLine]()
    @Published var battery=[Battery](){didSet{if oldValue.count != battery.count{onLayout?()}}}
    @Published var batteryStatus="Consultando dispositivos…"
    @Published var error=""
    @Published var compact:Bool {didSet{defaults.set(compact,forKey:"compact");onLayout?()}}
    @Published var presentation:String {didSet{defaults.set(presentation,forKey:"presentation");onLayout?()}}
    @Published var menuBarTitle:Bool {didSet{defaults.set(menuBarTitle,forKey:"menuBarTitle")}}
    @Published var expanded=true {didSet{onLayout?()}}
    @Published var automateBrowsers: Bool {
        didSet {
            defaults.set(automateBrowsers, forKey: "automateBrowsers")
            if polling { refreshAfterPoll = true } else { tick() }
        }
    }
    private let browserAutomation = BrowserAutomation()
    @Published var source:String {didSet{defaults.set(source,forKey:"source");tick()}}
    @Published var theme:String {didSet{defaults.set(theme,forKey:"theme")}}
    @Published var layout:String {didSet{defaults.set(layout,forKey:"layout");onLayout?()}}
    @Published var placement:String {didSet{defaults.set(placement,forKey:"placement");onLayout?()}}
    @Published var multiple:Bool {didSet{defaults.set(multiple,forKey:"multiple");onLayout?()}}
    @Published var behind:Bool {didSet{defaults.set(behind,forKey:"behind");onLayout?()}}
    @Published var hideFullscreen:Bool {didSet{defaults.set(hideFullscreen,forKey:"hideFullscreen")}}
    @Published var showBattery:Bool {didSet{defaults.set(showBattery,forKey:"showBattery");if showBattery{refreshBatteries()};onLayout?()}}
    @Published var showLyrics:Bool {didSet{defaults.set(showLyrics,forKey:"showLyrics");loadLyrics()}}
    @Published var onlineLyrics:Bool {didSet{defaults.set(onlineLyrics,forKey:"onlineLyrics");loadLyrics()}}
    @Published var loginEnabled=false
    var expandedWidth:CGFloat=470
    var onWidth:((CGFloat)->Void)?
    let defaults:UserDefaults
    let queue=DispatchQueue(label:"br.com.fhcalmeida.minibar.media",qos:.utility)
    private let commandQueue = DispatchQueue(label: "br.com.fhcalmeida.minibar.commands", qos: .userInitiated)
    private let artworkQueue = DispatchQueue(label: "br.com.fhcalmeida.minibar.artwork", qos: .utility)
    private var browserToRefresh: String?
    private var lastForegroundMediaApp: String?
    let batteryQueue=DispatchQueue(label:"br.com.fhcalmeida.minibar.battery",qos:.utility)
    @Published var pollingBattery=false
    let detailsQueue=DispatchQueue(label:"br.com.fhcalmeida.minibar.battery-details",qos:.background)
    var fastBatteryCache=[Battery]();var detailsBatteryCache=[Battery]()
    var lastDetails=Date.distantPast;var pollingDetails=false;var pendingBatteryRefresh=false;var pendingDetails=false
    var batteryTimer:Timer?;var deviceObserver:DeviceObserver?
    var timer:Timer?;var polling=false;var ticks=0;var onLayout:(()->Void)?;var onVisibility:(()->Void)?
    var lyricsTask:Task<Void,Never>?
    init(defaults:UserDefaults = .standard){
        self.defaults=defaults
        automateBrowsers = defaults.bool(forKey: "automateBrowsers")
        compact=true;presentation=defaults.string(forKey:"presentation") ?? "Widget";menuBarTitle=defaults.object(forKey:"menuBarTitle") as? Bool ?? true
        source=defaults.string(forKey:"source") ?? "Automática";theme=defaults.string(forKey:"theme") ?? "Escuro";layout="Horizontal";placement=defaults.string(forKey:"placement") ?? "Flutuante"
        multiple=defaults.bool(forKey:"multiple");behind=defaults.bool(forKey:"behind");hideFullscreen=defaults.object(forKey:"hideFullscreen") as? Bool ?? true;showBattery=defaults.object(forKey:"showBattery") as? Bool ?? true
        showLyrics=defaults.bool(forKey:"showLyrics");onlineLyrics=defaults.bool(forKey:"onlineLyrics")
        loginEnabled=SMAppService.mainApp.status == .enabled
    }
    func detachForDrag(){
        guard placement != "Flutuante" else{return}
        let layoutAction=onLayout;onLayout=nil;placement="Flutuante";onLayout=layoutAction
    }
    func start(){
        let observer=DeviceObserver();observer.onChange={[weak self] in self?.refreshBatteries(forceDetails:true)};observer.start();deviceObserver=observer
        refreshBatteries(forceDetails:true);tick()
        let mediaTimer = Timer(timeInterval: 0.5, repeats: true) { [weak self] _ in
            Task { @MainActor in self?.tick() }
        }
        mediaTimer.tolerance = 0.05
        RunLoop.main.add(mediaTimer, forMode: .common)
        timer = mediaTimer
        batteryTimer=Timer.scheduledTimer(withTimeInterval:3,repeats:true){[weak self]_ in Task{@MainActor in self?.refreshBatteries()}}
    }
    func stop(){timer?.invalidate();batteryTimer?.invalidate();deviceObserver?.stop();deviceObserver=nil}
    var lyric:String{lines.last(where:{$0.time<=track.position})?.text ?? ""}
    var selectedTheme:Theme{Theme.all.first(where:{$0.name==theme}) ?? Theme.all[1]}
    func tick(){
        onVisibility?();guard !polling else{return};polling=true;ticks+=1
        let source = self.source
        let foreground = NSWorkspace.shared.frontmostApplication?.bundleIdentifier
        let isBrowser = ScriptableBrowser.all.contains { $0.id == foreground }
        let isNative = nativeSources.contains { appID($0) == foreground }
        var preferredApp: String?
        if (isBrowser || isNative), foreground != lastForegroundMediaApp {
            lastForegroundMediaApp = foreground
            preferredApp = foreground
        }
        let browserToRefresh = self.browserToRefresh ?? (isBrowser ? preferredApp : nil)
        self.browserToRefresh = nil
        let current = track
        let preferred = preferredApp
        let useAutomation = automateBrowsers
        let automation = browserAutomation
        queue.async{[weak self] in
            var candidates=[Track]();var errors=[String]()
            for app in nativeSources where source=="Automática" || source==app {
                do{if let t=try nativeTrack(app){candidates.append(t)}}catch{errors.append(error.localizedDescription)}
            }
            if source == "Automática" || source == "Navegador" {
                if let browser = browserTrack() { candidates.append(browser) }
                if useAutomation {
                    let (tracks, browserErrors) = automation.poll(refreshing: browserToRefresh)
                    candidates.append(contentsOf: tracks)
                    errors.append(contentsOf: browserErrors)
                }
            }
            var displayTrack = selectMedia(candidates, current: current, preferredApp: preferred)
            // The browser timestamp is only used to check freshness in browserTrack().
            displayTrack.updated=0
            let chosen=displayTrack
            Task{@MainActor in guard let self else{return};self.polling=false
                guard self.source == source, self.automateBrowsers == useAutomation else {
                    self.refreshAfterPoll = false
                    self.tick()
                    return
                }
                let changed=self.track.key != chosen.key
                if self.track != chosen { self.track=chosen }
                if changed || self.pendingPlaying == chosen.playing {
                    self.playbackTask?.cancel()
                    self.pendingPlaying = nil
                }
                if changed{self.refreshArtwork(chosen);self.loadLyrics()}
                self.adaptWidth(reset:changed)
                if self.refreshAfterPoll {
                    self.refreshAfterPoll = false
                    self.tick()
                }
                if !errors.isEmpty && chosen.title.isEmpty {
                    let message = errors.joined(separator:"\n")
                    if self.error != message { self.error = message }
                }
            }
        }
    }
    private func refreshArtwork(_ track: Track) {
        artwork = nil
        let key = track.key
        artworkTask?.cancel()
        artworkTask = Task { [weak self] in
            guard let self else { return }
            let image: NSImage?
            if ["Music", "Spotify"].contains(track.source) {
                image = await withCheckedContinuation { continuation in
                    self.artworkQueue.async {
                        continuation.resume(returning: try? nativeArtwork(track.source))
                    }
                }
            } else if let url = URL(string: track.artwork), url.scheme == "https" {
                let request = URLRequest(url: url, timeoutInterval: 5)
                if let (data, response) = try? await URLSession.shared.data(for: request),
                   (response as? HTTPURLResponse)?.statusCode == 200, data.count <= 8_000_000 {
                    image = NSImage(data: data)
                } else {
                    image = nil
                }
            } else {
                image = nil
            }
            guard !Task.isCancelled, self.track.key == key else { return }
            self.artwork = image
        }
    }

    func refreshBatteries(forceDetails:Bool=false){
        guard showBattery else{return}
        if forceDetails || Date().timeIntervalSince(lastDetails)>=30{refreshBatteryDetails()}
        guard !pollingBattery else{pendingBatteryRefresh=true;return};pollingBattery=true
        batteryQueue.async{[weak self] in
            let result=Result{try fastBatteries()}
            Task{@MainActor in guard let self else{return};self.pollingBattery=false
                switch result{
                case .success(let devices):self.fastBatteryCache=devices;self.publishBatteries()
                case .failure:self.batteryStatus="Consulta de bateria indisponível"
                }
                if self.pendingBatteryRefresh{self.pendingBatteryRefresh=false;self.refreshBatteries()}
            }
        }
    }
    func refreshBatteryDetails(){
        guard !pollingDetails else{pendingDetails=true;return};pollingDetails=true;lastDetails=Date()
        detailsQueue.async{[weak self] in
            let devices=detailedBatteries()
            Task{@MainActor in guard let self else{return};self.pollingDetails=false;self.detailsBatteryCache=devices
                self.refreshBatteries()
                if self.pendingDetails{self.pendingDetails=false;self.refreshBatteryDetails()}
            }
        }
    }
    func publishBatteries(){
        let devices = visibleBatteries(fast:fastBatteryCache,details:detailsBatteryCache)
        if battery != devices { battery = devices }
        let status = devices.isEmpty ? "Nenhum dispositivo com bateria detectado" : ""
        if batteryStatus != status { batteryStatus = status }
    }
    func adaptWidth(reset:Bool){
        let text=showLyrics && !lyric.isEmpty ? lyric:track.title
        let measured=(text as NSString).size(withAttributes:[.font:NSFont.systemFont(ofSize:14,weight:.semibold)]).width
        let width=max(reset ? 470:expandedWidth,min(1100,measured+235))
        if width != expandedWidth{expandedWidth=width;onWidth?(width)}
    }
    @Published private(set) var feedbackAction: String?
    @Published private var pendingPlaying: Bool?
    private var feedbackTask: Task<Void, Never>?
    private var artworkTask: Task<Void, Never>?
    private var playbackTask: Task<Void, Never>?
    private var refreshAfterPoll = false
    var displayPlaying: Bool { pendingPlaying ?? track.playing }

    func command(_ action: String, _ position: Double = 0) {
        let track = self.track
        guard !track.source.isEmpty,
              track.browserTab == nil || automateBrowsers,
              track.canSkip != false || !["next", "previous"].contains(action)
        else { return }
        if action == "open", track.browserTab == nil, nativeSources.contains(track.source),
           let app = NSRunningApplication.runningApplications(withBundleIdentifier: appID(track.source)).first,
           app.activate(options: []) {
            return
        }
        if ["previous", "toggle", "next"].contains(action) {
            feedbackTask?.cancel()
            feedbackAction = action
            feedbackTask = Task { [weak self] in
                try? await Task.sleep(for: .milliseconds(240))
                if !Task.isCancelled { self?.feedbackAction = nil }
            }
        }
        if action == "toggle" {
            let expected = !displayPlaying
            playbackTask?.cancel()
            pendingPlaying = expected
            playbackTask = Task { [weak self] in
                try? await Task.sleep(for: .seconds(2))
                if !Task.isCancelled { self?.pendingPlaying = nil }
            }
        }
        commandQueue.async { [weak self] in
            do {
                if let tab = track.browserTab { try BrowserAutomation.command(action, target: tab, position: position) }
                else if track.source == "Browser" { try commandBrowser(action, track, position) }
                else { try commandNative(track.source, action, position) }
                if track.source != "Browser", action != "open" {
                    Task { @MainActor in
                        guard let self else { return }
                        self.browserToRefresh = track.browserTab?.browser ?? self.browserToRefresh
                        if self.polling { self.refreshAfterPoll = true }
                        else { self.tick() }
                    }
                }
            } catch {
                Task { @MainActor in self?.error = error.localizedDescription }
            }
        }
    }

    func loadLyrics(){
        lyricsTask?.cancel();lines=[];let t=track;guard showLyrics,!t.title.isEmpty else{return}
        let local=support.appendingPathComponent("Letras/\(t.localKey).lrc")
        if let text=try? String(contentsOf:local,encoding:.utf8){lines=parseLRC(text);return}
        guard onlineLyrics else{return}
        lyricsTask=Task{[weak self] in do{
            var url=URLComponents(string:"https://lrclib.net/api/get")!
            url.queryItems=[URLQueryItem(name:"track_name",value:t.title),URLQueryItem(name:"artist_name",value:t.artist)]
            if !t.album.isEmpty{url.queryItems?.append(URLQueryItem(name:"album_name",value:t.album))}
            if t.duration>0{url.queryItems?.append(URLQueryItem(name:"duration",value:String(Int(t.duration.rounded()))))}
            var request=URLRequest(url:url.url!);request.timeoutInterval=7;request.setValue("MiniBar-macOS/0.1.0 (+https://github.com/Fernando-Almeida582/MiniBar)",forHTTPHeaderField:"User-Agent")
            let (data,response)=try await URLSession.shared.data(for:request)
            guard !Task.isCancelled,(response as? HTTPURLResponse)?.statusCode==200,data.count<=1024*1024,self?.track.key==t.key else{return}
            let object=try JSONSerialization.jsonObject(with:data) as? [String:Any]
            if let lrc=object?["syncedLyrics"] as? String{self?.lines=parseLRC(lrc)}
        }catch{/* Keep track title when lyrics are unavailable. */}}
    }
    func importLyrics(){
        guard !track.title.isEmpty else{error="Reproduza uma faixa antes de associar a letra.";return}
        let panel=NSOpenPanel();panel.allowedContentTypes=[.plainText];panel.allowsOtherFileTypes=true;panel.message="Selecione a letra sincronizada .lrc desta faixa."
        guard panel.runModal() == .OK,let url=panel.url else{return}
        do{let text=try String(contentsOf:url,encoding:.utf8);guard !parseLRC(text).isEmpty else{throw MediaError(message:"O arquivo não contém marcações LRC válidas.")}
            let dir=support.appendingPathComponent("Letras");try FileManager.default.createDirectory(at:dir,withIntermediateDirectories:true)
            try text.write(to:dir.appendingPathComponent("\(track.localKey).lrc"),atomically:true,encoding:.utf8);showLyrics=true;loadLyrics()
        }catch{self.error=error.localizedDescription}
    }
    func setLogin(_ enabled:Bool){do{if enabled{try SMAppService.mainApp.register()}else{try SMAppService.mainApp.unregister()};loginEnabled=SMAppService.mainApp.status == .enabled;if enabled && !loginEnabled{error="Autorize o MiniBar em Ajustes do Sistema → Geral → Itens de Início."}}catch{self.error=error.localizedDescription}}
}
