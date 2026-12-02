import AppKit
import SwiftUI
import ServiceManagement

private final class WidgetHostingView<Content: View>: NSHostingView<Content> {
    override func acceptsFirstMouse(for event: NSEvent?) -> Bool { true }
}

@main struct MiniBarApp {
    static func main(){
        if CommandLine.arguments.contains("--browser-host"){do{try browserHost()}catch{fputs("\(error)\n",stderr)};return}
        if CommandLine.arguments.contains("--battery-diagnostic"){do{let start=Date();let fast=try fastBatteries();for device in fast{print("\(device.symbol): \(device.label)")};print(String(format:"Consulta rápida: %.3f s",Date().timeIntervalSince(start)));for device in visibleBatteries(fast:fast,details:detailedBatteries()){print("Completa • \(device.symbol): \(device.label)")}}catch{fputs("\(error)\n",stderr);exit(1)};return}
        if let index=CommandLine.arguments.firstIndex(of:"--render-previews"),CommandLine.arguments.count>index+1{do{_ = NSApplication.shared;try renderWidgetPreviews(to:URL(fileURLWithPath:CommandLine.arguments[index+1]));return}catch{fputs("\(error)\n",stderr);exit(1)}}
        if CommandLine.arguments.contains("--test-widget-window"){do{_ = NSApplication.shared;try verifyWidgetWindowReuse();print("Janela preservada em 20 alternâncias: OK");return}catch{fputs("\(error)\n",stderr);exit(1)}}
        if CommandLine.arguments.contains("--self-test"){do{try selfTest();print("MiniBar: letras, temas e protocolo OK")}catch{fputs("\(error)\n",stderr);exit(1)};return}
        let app=NSApplication.shared;let delegate=AppDelegate();app.delegate=delegate;app.setActivationPolicy(.accessory);app.run();withExtendedLifetime(delegate){}
    }
}
@MainActor final class AppDelegate:NSObject,NSApplicationDelegate {
    let player:Player
    override init(){player=Player();super.init()}
    init(player:Player){self.player=player;super.init()}
    var offscreenValidation=false
    var panels=[NSPanel]();var status:NSStatusItem!;var settings:NSWindow?
    var applyingLayout=false
    var lastPlacement:String?
    func applicationDidFinishLaunching(_ notification:Notification){
        status=NSStatusBar.system.statusItem(withLength:NSStatusItem.squareLength);status.button?.image=NSImage(systemSymbolName:"waveform",accessibilityDescription:"MiniBar")
        let menu=NSMenu();menu.delegate=self;status.menu=menu
        player.onLayout={[weak self] in self?.rebuild()};player.onVisibility={[weak self] in self?.visibility()};player.onWidth={[weak self] width in self?.resize(width)}
        NotificationCenter.default.addObserver(self,selector:#selector(rebuild),name:NSApplication.didChangeScreenParametersNotification,object:nil)
        rebuild();player.start()
    }
    @objc func rebuild(){
        applyingLayout=true;defer{applyingLayout=false;lastPlacement=player.placement}
        updateStatusItem()
        guard player.presentation != "Barra de menus" else{panels.forEach{$0.close()};panels=[];return}
        let screens=player.multiple ? NSScreen.screens:Array(NSScreen.screens.prefix(1))
        let previous=panels
        var next=[NSPanel]()
        for (index,screen) in screens.enumerated(){
            let size=widgetSize(vertical:player.layout=="Vertical",compact:player.compact,expanded:player.expanded,titleWidth:player.expandedWidth,availableWidth:screen.visibleFrame.width,batteryCount:player.battery.count,showBattery:player.showBattery)
            let panel:NSPanel
            let reused=index<previous.count
            if reused{panel=previous[index]}
            else{
                panel=NSPanel(contentRect:NSRect(origin:.zero,size:size),styleMask:[.borderless,.nonactivatingPanel],backing:.buffered,defer:false)
                panel.isOpaque=false;panel.backgroundColor = .clear;panel.hasShadow=true;panel.isMovableByWindowBackground=true
                panel.collectionBehavior=[.canJoinAllSpaces,.fullScreenAuxiliary];panel.isReleasedWhenClosed=false
                let host=WidgetHostingView(rootView:Widget().environmentObject(player));host.sizingOptions=[];panel.contentView=host
                panel.identifier=NSUserInterfaceItemIdentifier("\(index)");panel.delegate=self
            }
            panel.level=player.behind ? .normal:.floating
            let visible=screen.visibleFrame
            var frame=widgetFrameKeepingTopRight(panel.frame,size:size,visible:visible)
            if !reused || lastPlacement != player.placement {
                if player.placement=="Flutuante" {
                    if let saved=player.defaults.string(forKey:"anchor-\(index)"){
                        let anchor=NSPointFromString(saved)
                        frame=widgetFrameKeepingTopRight(NSRect(x:anchor.x-size.width,y:anchor.y-size.height,width:size.width,height:size.height),size:size,visible:visible)
                    }else if let saved=player.defaults.string(forKey:"origin-\(index)"){
                        frame=widgetFrameKeepingTopRight(NSRect(origin:NSPointFromString(saved),size:size),size:size,visible:visible)
                    }else{frame=NSRect(x:visible.minX+14,y:visible.minY+14,width:size.width,height:size.height)}
                }else{frame=NSRect(x:player.placement=="Fixo à direita" ? visible.maxX-size.width-14:visible.minX+14,y:visible.minY+14,width:size.width,height:size.height)}
            }
            panel.setFrame(frame,display:true)
            savePosition(panel)
            if !reused && !offscreenValidation{if player.behind{panel.orderBack(nil)}else{panel.orderFrontRegardless()}}
            next.append(panel)
        }
        for extra in previous.dropFirst(next.count){extra.close()}
        panels=next;visibility()
    }
    func savePosition(_ window:NSWindow){
        guard player.placement=="Flutuante",let id=window.identifier?.rawValue else{return}
        player.defaults.set(NSStringFromPoint(window.frame.origin),forKey:"origin-\(id)")
        player.defaults.set(NSStringFromPoint(NSPoint(x:window.frame.maxX,y:window.frame.maxY)),forKey:"anchor-\(id)")
    }
    func resize(_ width:CGFloat){
        guard player.layout=="Horizontal",!player.compact else{return}
        rebuild() // Width changes may alter the number of device rows as well as the width.
    }
    @objc func show(){if player.presentation=="Barra de menus"{player.presentation="Ambos"};panels.forEach{$0.orderFrontRegardless()}}
    private var lastStatus: StatusSnapshot?
    private struct StatusSnapshot: Equatable {
        let presentation: String
        let showTitle: Bool
        let title: String
        let artist: String
        let playing: Bool
        let artwork: ObjectIdentifier?
    }

    func updateStatusItem(){
        guard let button=status?.button else{return}
        let inBar=player.presentation != "Widget"
        let snapshot = StatusSnapshot(presentation: player.presentation, showTitle: player.menuBarTitle,
                                      title: player.track.title, artist: player.track.artist, playing: player.track.playing,
                                      artwork: inBar ? player.artwork.map(ObjectIdentifier.init) : nil)
        guard snapshot != lastStatus else { return }
        lastStatus = snapshot
        status.length=inBar && player.menuBarTitle ? NSStatusItem.variableLength:NSStatusItem.squareLength
        button.title=inBar && player.menuBarTitle ? String((player.track.title.isEmpty ? "MiniBar":player.track.title).prefix(28)):""
        button.font=NSFont.systemFont(ofSize:12,weight:.medium);button.imagePosition = .imageLeading
        if inBar,let artwork=player.artwork,let image=artwork.copy() as? NSImage{image.size=NSSize(width:18,height:18);button.image=image}
        else{button.image=NSImage(systemSymbolName:player.track.playing ? "waveform":"music.note",accessibilityDescription:"MiniBar")}
        button.toolTip="MiniBar • \(player.track.title)\n\(player.track.artist)\nClique para controles e preferências"
    }
    @objc func previous(){player.command("previous")}
    @objc func next(){player.command("next")}
    @objc func openOrigin(){player.command("open")}
    @objc func backTen(){player.command("seek",max(0,player.track.position-10))}
    @objc func forwardTen(){player.command("seek",min(player.track.duration,player.track.position+10))}
    @objc func toggle(){player.command("toggle")}
    @objc func importLyrics(){player.importLyrics()}
    @objc func preferences(){
        if settings==nil{let window=NSWindow(contentRect:NSRect(x:0,y:0,width:570,height:660),styleMask:[.titled,.closable,.resizable],backing:.buffered,defer:false);window.title="MiniBar • Preferências";window.isReleasedWhenClosed=false;window.contentView=NSHostingView(rootView:Preferences().environmentObject(player));window.center();settings=window}
        settings?.makeKeyAndOrderFront(nil);NSApp.activate(ignoringOtherApps:true)
    }
    @objc func quit(){NSApp.terminate(nil)}
    func applicationWillTerminate(_ notification:Notification){player.stop()}
    func visibility(){
        updateStatusItem();guard !offscreenValidation else{return}
        guard player.placement != "Flutuante",player.hideFullscreen else{for panel in panels where !panel.isVisible{panel.orderFrontRegardless()};return}
        guard !panels.isEmpty else { return }
        let windows=CGWindowListCopyWindowInfo([.optionOnScreenOnly,.excludeDesktopElements],kCGNullWindowID) as? [[String:Any]] ?? []
        let primaryHeight=NSScreen.screens.first?.frame.maxY ?? 0
        for panel in panels {
            guard let screen=panel.screen else{continue}
            let screenRect=CGRect(x:screen.frame.minX,y:primaryHeight-screen.frame.maxY,width:screen.frame.width,height:screen.frame.height)
            let covered=windows.contains{info in
                guard (info[kCGWindowLayer as String] as? Int)==0,(info[kCGWindowOwnerPID as String] as? Int32) != getpid(),let raw=info[kCGWindowBounds as String] as? [String:Any],let rect=CGRect(dictionaryRepresentation:raw as CFDictionary)else{return false}
                let owner=info[kCGWindowOwnerName as String] as? String ?? "";guard !["Dock","Window Server","SystemUIServer"].contains(owner)else{return false}
                return rect.insetBy(dx:-2,dy:-2).contains(screenRect)
            }
            if covered{panel.orderOut(nil)}else if !panel.isVisible{if player.behind{panel.orderBack(nil)}else{panel.orderFrontRegardless()}}
        }
    }
}
extension AppDelegate:NSMenuDelegate {
    func menuWillOpen(_ menu:NSMenu){
        menu.removeAllItems()
        if !player.track.title.isEmpty{menu.addItem(withTitle:player.track.title,action:nil,keyEquivalent:"");menu.addItem(withTitle:player.track.artist,action:nil,keyEquivalent:"");menu.addItem(.separator())}
        for (title,selector) in [("Abrir origem",#selector(openOrigin)),("Anterior",#selector(previous)),(player.track.playing ? "Pausar":"Reproduzir",#selector(toggle)),("Próxima",#selector(next)),("Voltar 10 segundos",#selector(backTen)),("Avançar 10 segundos",#selector(forwardTen))] {
            let item=menu.addItem(withTitle:title,action:selector,keyEquivalent:"");item.target=self
        }
        menu.addItem(.separator())
        if player.showBattery{for device in player.battery{let item=menu.addItem(withTitle:device.label,action:nil,keyEquivalent:"");item.image=NSImage(systemSymbolName:device.symbol,accessibilityDescription:device.name)};menu.addItem(.separator())}
        for (title,selector,key) in [("Mostrar widget",#selector(show),""),("Preferências…",#selector(preferences),","),("Associar letra .lrc…",#selector(importLyrics),""),("Sair",#selector(quit),"q")] {let item=menu.addItem(withTitle:title,action:selector,keyEquivalent:key);item.target=self}
    }
}
extension AppDelegate:NSWindowDelegate {
    func windowDidMove(_ notification:Notification){guard !applyingLayout,let window=notification.object as? NSWindow else{return};savePosition(window)}
}
struct Widget:View {
    @EnvironmentObject var p:Player
    var theme:Theme{p.selectedTheme}
    var body:some View {
        VStack(spacing:p.compact ? 6:8){
            ZStack(alignment:.trailing){
                DragGrip{p.detachForDrag()}.frame(height:12).padding(.horizontal,32).help("Arraste aqui para mover o MiniBar")
                ExpandControl(expanded:p.expanded,accent:rgb(theme.accent)){p.expanded.toggle()}
            }
            if p.layout=="Vertical"{art.frame(width:p.compact ? 124:110,height:p.compact ? 124:110);labels;if p.expanded{controls}}
            else{HStack(spacing:14){art.fixedSize();labels.frame(minWidth:0,maxWidth:.infinity);if p.expanded{controls.fixedSize()}}}
            if p.expanded {
                if p.track.duration>0{SeekBar().environmentObject(p)}
                if p.showBattery{batterySummary}
            }
        }.padding(p.compact ? 10:14).frame(maxWidth:.infinity,maxHeight:.infinity)
        .foregroundStyle(rgb(theme.fg)).background(p.theme=="Adaptativo" ? p.adaptiveColor:rgb(theme.bg).opacity(p.theme=="Padrão (transparente)" ? 0.55:0.96),in:RoundedRectangle(cornerRadius:16))
        .overlay{RoundedRectangle(cornerRadius:16).strokeBorder(rgb(theme.accent).opacity(0.25))}
        .contextMenu {
            Button("Abrir origem") { p.command("open") }
            Menu("Tamanho") {
                Picker("Tamanho", selection: $p.compact) {
                    Text("Compacto").tag(true)
                    Text("Grande").tag(false)
                }
                .pickerStyle(.inline)
            }
            Menu("Layout") {
                Picker("Layout", selection: $p.layout) {
                    Text("Horizontal").tag("Horizontal")
                    Text("Vertical").tag("Vertical")
                }
                .pickerStyle(.inline)
            }
            Menu("Posição") {
                Picker("Posição", selection: $p.placement) {
                    Text("Flutuante").tag("Flutuante")
                    Text("Fixo à esquerda").tag("Fixo à esquerda")
                    Text("Fixo à direita").tag("Fixo à direita")
                }
                .pickerStyle(.inline)
            }
            Button("Somente na barra de menus") { p.presentation = "Barra de menus" }
            Button("Preferências…") { (NSApp.delegate as? AppDelegate)?.preferences() }
            Divider()
            Button("Sair") { NSApp.terminate(nil) }
        }
    }
    var batterySummary:some View {
        DeviceBatteryGrid(devices:p.battery,status:p.batteryStatus)
    }
    private var artworkSize: CGFloat {
        p.layout == "Vertical" ? (p.compact ? 124 : 110) : horizontalArtworkSize(compact: p.compact)
    }
    var art:some View{MediaLink(enabled:!p.track.source.isEmpty,accent:rgb(theme.accent),action:{p.command("open")}){
        Group{if let image=p.artwork{Image(nsImage:image).resizable().scaledToFill()}else{Image(systemName:"music.note").resizable().scaledToFit().padding(12)}}.frame(width:artworkSize,height:artworkSize).clipped().clipShape(RoundedRectangle(cornerRadius:9))
    }.help("Abrir \(p.track.source)")}
    var labels:some View{MediaLink(enabled:!p.track.source.isEmpty,accent:rgb(theme.accent),action:{p.command("open")}){
        VStack(alignment:p.layout=="Vertical" ? .center:.leading,spacing:4){Text(p.showLyrics && !p.lyric.isEmpty ? p.lyric:(p.track.title.isEmpty ? "MiniBar":p.track.title)).font(.system(size:p.compact ? 12:14,weight:.semibold)).lineLimit(p.layout=="Vertical" && p.compact ? 2:1).multilineTextAlignment(p.layout=="Vertical" ? .center:.leading).fixedSize(horizontal:false,vertical:p.layout=="Vertical")
            Text(p.track.artist.isEmpty ? "Reproduza no Music, Spotify ou navegador":p.track.artist).font(.caption).opacity(0.75).lineLimit(1).frame(maxWidth:.infinity,alignment:p.layout=="Vertical" ? .center:.leading)
        }.frame(maxWidth:.infinity,alignment:p.layout=="Vertical" ? .center:.leading).padding(.horizontal,5).padding(.vertical,4)
    }.help("Clique para abrir a origem\n\(p.track.title)\n\(p.track.artist)\n\(p.track.source)")}
    var controls: some View {
        HStack(spacing: 3) {
            playbackButton("previous", symbol: "backward.end.fill", label: "Anterior")
            playbackButton("toggle", symbol: p.displayPlaying ? "pause.fill" : "play.fill",
                           label: p.displayPlaying ? "Pausar" : "Reproduzir")
            playbackButton("next", symbol: "forward.end.fill", label: "Próxima")
        }
        .disabled(p.track.source.isEmpty)
    }

    private func playbackButton(_ action: String, symbol: String, label: String) -> some View {
        Button { p.command(action) } label: {
            Image(systemName: symbol)
                .font(.system(size: action == "toggle" ? 15 : 12, weight: .semibold))
                .frame(width: 23, height: 26)
                .background(rgb(theme.accent).opacity(p.feedbackAction == action ? 0.35 : 0),
                            in: RoundedRectangle(cornerRadius: 5))
                .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(label)
        .disabled(action != "toggle" && p.track.canSkip == false)
    }
    func time(_ seconds:Double)->String{String(format:"%d:%02d",max(0,Int(seconds))/60,max(0,Int(seconds))%60)}
}
struct Preferences:View {
    @EnvironmentObject var p:Player
    @State private var extensionID=""
    @State private var browser=BrowserTarget.brave
    var body:some View{Form{
        Section("Reprodução"){
            Picker("Origem",selection:$p.source){ForEach(["Automática","Music","Spotify","QuickTime Player","VLC","Navegador"],id:\.self){Text($0)}}
            Text("Autorize os aplicativos em Privacidade e Segurança → Automação quando o macOS pedir.").font(.caption).foregroundStyle(.secondary)
        }
        Section("Aparência e posição"){
            Picker("Exibir em",selection:$p.presentation){ForEach(["Widget","Barra de menus","Ambos"],id:\.self){Text($0)}}
            Toggle("Mostrar título da faixa na barra de menus",isOn:$p.menuBarTitle)
            Toggle("Modo compacto",isOn:$p.compact)
            Text("No modo compacto, use a seta para expandir os controles. Arraste pela alça superior para mover.").font(.caption).foregroundStyle(.secondary)
            Picker("Tema",selection:$p.theme){ForEach(Theme.all){Text($0.name).tag($0.name)}}
            Picker("Layout",selection:$p.layout){Text("Horizontal").tag("Horizontal");Text("Vertical").tag("Vertical")}
            Picker("Posição",selection:$p.placement){ForEach(["Flutuante","Fixo à esquerda","Fixo à direita"],id:\.self){Text($0)}}
            Toggle("Exibir em todos os monitores",isOn:$p.multiple)
            Toggle("Ficar atrás das janelas",isOn:$p.behind)
            Toggle("Ocultar em tela cheia no modo fixo",isOn:$p.hideFullscreen)
            Toggle("Exibir bateria dos dispositivos compatíveis",isOn:$p.showBattery)
            Button("Atualizar baterias agora"){p.refreshBatteries()}.disabled(p.pollingBattery)
        }
        Section("Letras"){
            Toggle("Exibir letra sincronizada no título",isOn:$p.showLyrics)
            Toggle("Buscar letras no LRCLIB",isOn:$p.onlineLyrics)
            Text("A busca online envia título, artista, álbum e duração ao LRCLIB. Letras locais têm prioridade.").font(.caption).foregroundStyle(.secondary)
            Button("Associar arquivo .lrc à faixa atual…"){p.importLyrics()}
        }
        Section("Navegadores"){
            Toggle("Controlar mídia sem extensão", isOn: $p.automateBrowsers)
            Text("No navegador, ative Permitir JavaScript de Eventos Apple no menu de desenvolvimento. Autorize o MiniBar quando o macOS pedir.").font(.caption).foregroundStyle(.secondary)
            Text("Carregue a pasta BrowserExtension como extensão descompactada no Chrome, Edge ou Brave. Copie o ID da extensão abaixo; mantenha o .app na pasta definitiva.").font(.caption)
            Picker("Navegador",selection:$browser){ForEach(BrowserTarget.allCases){Text($0.rawValue).tag($0)}}
            TextField("ID da extensão",text:$extensionID)
            Button("Conectar extensão a este aplicativo"){do{try installBrowserHost(extensionID:extensionID,browser:browser);p.error="Conexão com \(browser.rawValue) configurada. Recarregue a extensão e a aba de mídia."}catch{p.error=error.localizedDescription}}
        }
        Section("Sistema"){
            Toggle("Iniciar ao entrar no macOS",isOn:Binding(get:{p.loginEnabled},set:{p.setLogin($0)}))
            Button("Abrir pasta de dados"){do{try prepareFolder();NSWorkspace.shared.open(support)}catch{p.error=error.localizedDescription}}
            if !p.error.isEmpty{Text(p.error).font(.caption).textSelection(.enabled);Button("Limpar mensagem"){p.error=""}}
        }
    }.formStyle(.grouped).frame(minWidth:540,minHeight:600)}
}
