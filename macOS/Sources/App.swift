import AppKit
import SwiftUI
import ServiceManagement

@main struct MiniBarApp {
    static func main(){
        if CommandLine.arguments.contains("--browser-host"){do{try browserHost()}catch{fputs("\(error)\n",stderr)};return}
        if CommandLine.arguments.contains("--self-test"){do{try selfTest();print("MiniBar: letras, temas e protocolo OK")}catch{fputs("\(error)\n",stderr);exit(1)};return}
        let app=NSApplication.shared;let delegate=AppDelegate();app.delegate=delegate;app.setActivationPolicy(.accessory);app.run();withExtendedLifetime(delegate){}
    }
}
@MainActor final class AppDelegate:NSObject,NSApplicationDelegate {
    let player=Player();var panels=[NSPanel]();var status:NSStatusItem!;var settings:NSWindow?
    func applicationDidFinishLaunching(_ notification:Notification){
        status=NSStatusBar.system.statusItem(withLength:NSStatusItem.squareLength);status.button?.image=NSImage(systemSymbolName:"waveform",accessibilityDescription:"MiniBar")
        let menu=NSMenu()
        for (title,selector,key) in [("Mostrar MiniBar",#selector(show),""),("Reproduzir / pausar",#selector(toggle),""),("Preferências…",#selector(preferences),","),("Associar letra .lrc…",#selector(importLyrics),""),("Sair",#selector(quit),"q")] {let item=menu.addItem(withTitle:title,action:selector,keyEquivalent:key);item.target=self};status.menu=menu
        player.onLayout={[weak self] in self?.rebuild()};player.onVisibility={[weak self] in self?.visibility()};player.onWidth={[weak self] width in self?.resize(width)}
        NotificationCenter.default.addObserver(self,selector:#selector(rebuild),name:NSApplication.didChangeScreenParametersNotification,object:nil)
        rebuild();player.start()
    }
    @objc func rebuild(){
        panels.forEach{$0.orderOut(nil)};panels=[]
        let screens=player.multiple ? NSScreen.screens:Array(NSScreen.screens.prefix(1))
        for (index,screen) in screens.enumerated(){
            let vertical=player.layout=="Vertical";let size=NSSize(width:vertical ? 240:min(player.expandedWidth,screen.visibleFrame.width-28),height:vertical ? 310:124)
            let p=NSPanel(contentRect:NSRect(origin:.zero,size:size),styleMask:[.borderless,.nonactivatingPanel],backing:.buffered,defer:false)
            p.isOpaque=false;p.backgroundColor = .clear;p.hasShadow=true;p.level=player.behind ? .normal:.floating;p.isMovableByWindowBackground=player.placement=="Flutuante";p.collectionBehavior=[.canJoinAllSpaces,.fullScreenAuxiliary];p.isReleasedWhenClosed=false
            p.contentView=NSHostingView(rootView:Widget().environmentObject(player));p.setContentSize(size)
            let frame=screen.visibleFrame
            var origin=NSPoint(x:player.placement=="Fixo à direita" ? frame.maxX-size.width-14:frame.minX+14,y:frame.minY+14)
            if player.placement=="Flutuante",let saved=player.defaults.string(forKey:"origin-\(index)"){let candidate=NSPointFromString(saved);if screen.frame.intersects(NSRect(origin:candidate,size:size)){origin=candidate}}
            p.setFrameOrigin(origin);p.delegate=self;p.identifier=NSUserInterfaceItemIdentifier("\(index)");if player.behind{p.orderBack(nil)}else{p.orderFrontRegardless()};panels.append(p)
        };visibility()
    }
    func resize(_ width:CGFloat){
        guard player.layout=="Horizontal" else{return}
        for panel in panels{guard let screen=panel.screen else{continue};var frame=panel.frame
            frame.size.width=min(width,max(240,screen.visibleFrame.width-28))
            if player.placement=="Fixo à direita"{frame.origin.x=screen.visibleFrame.maxX-frame.width-14}
            else{frame.origin.x=min(frame.origin.x,screen.visibleFrame.maxX-frame.width-14)}
            panel.setFrame(frame,display:true)
        }
    }
    @objc func show(){panels.forEach{$0.orderFrontRegardless()}}
    @objc func toggle(){player.command("toggle")}
    @objc func importLyrics(){player.importLyrics()}
    @objc func preferences(){
        if settings==nil{let window=NSWindow(contentRect:NSRect(x:0,y:0,width:570,height:660),styleMask:[.titled,.closable,.resizable],backing:.buffered,defer:false);window.title="MiniBar • Preferências";window.isReleasedWhenClosed=false;window.contentView=NSHostingView(rootView:Preferences().environmentObject(player));window.center();settings=window}
        settings?.makeKeyAndOrderFront(nil);NSApp.activate(ignoringOtherApps:true)
    }
    @objc func quit(){NSApp.terminate(nil)}
    func visibility(){
        guard player.placement != "Flutuante",player.hideFullscreen else{for panel in panels where !panel.isVisible{panel.orderFrontRegardless()};return}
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
extension AppDelegate:NSWindowDelegate {
    func windowDidMove(_ notification:Notification){guard player.placement=="Flutuante",let window=notification.object as? NSWindow,let id=window.identifier?.rawValue else{return};player.defaults.set(NSStringFromPoint(window.frame.origin),forKey:"origin-\(id)")}
}
struct Widget:View {
    @EnvironmentObject var p:Player
    var theme:Theme{p.selectedTheme}
    var body:some View {
        VStack(spacing:8){
            if p.layout=="Vertical"{art.frame(width:110,height:110);labels;controls}
            else{HStack(spacing:12){art.frame(width:52,height:52);labels;controls}}
            if p.track.duration>0{Slider(value:Binding(get:{min(max(0,p.track.position),p.track.duration)},set:{p.command("seek",$0)}),in:0...max(1,p.track.duration)).tint(rgb(theme.accent)).help("\(time(p.track.position)) / \(time(p.track.duration))")}
            if p.showBattery{HStack(spacing:10){if p.battery.isEmpty{Image(systemName:"battery.0percent");Text(p.batteryStatus).lineLimit(1)}else{ForEach(p.battery){b in Label("\(b.name) \(b.percent)%",systemImage:"battery.75percent")}}}.font(.caption2).opacity(0.8)}
        }.padding(14).frame(maxWidth:.infinity,maxHeight:.infinity)
        .foregroundStyle(rgb(theme.fg)).background(p.theme=="Adaptativo" ? artworkColor(p.artwork):rgb(theme.bg).opacity(p.theme=="Padrão (transparente)" ? 0.55:0.96),in:RoundedRectangle(cornerRadius:16))
        .overlay{RoundedRectangle(cornerRadius:16).strokeBorder(rgb(theme.accent).opacity(0.25))}
        .contextMenu{Button("Abrir origem"){p.command("open")};Button("Letra local .lrc…"){p.importLyrics()};Button("Preferências…"){(NSApp.delegate as? AppDelegate)?.preferences()};Divider();Button("Sair"){NSApp.terminate(nil)}}
    }
    var art:some View{Group{if let image=p.artwork{Image(nsImage:image).resizable().scaledToFill()}else{Image(systemName:"music.note").resizable().scaledToFit().padding(12)}}.clipShape(RoundedRectangle(cornerRadius:9)).onTapGesture{p.command("open")}.help("Abrir \(p.track.source)")}
    var labels:some View{VStack(alignment:.leading,spacing:4){Text(p.showLyrics && !p.lyric.isEmpty ? p.lyric:(p.track.title.isEmpty ? "MiniBar":p.track.title)).font(.system(size:14,weight:.semibold)).lineLimit(1)
        Text(p.track.artist.isEmpty ? "Reproduza no Music, Spotify ou navegador":p.track.artist).font(.caption).opacity(0.75).lineLimit(1)
    }.frame(maxWidth:.infinity,alignment:.leading).onTapGesture{p.command("open")}.help("\(p.track.title)\n\(p.track.artist)\n\(p.track.source)")}
    var controls:some View{HStack(spacing:12){Button{p.command("previous")}label:{Image(systemName:"backward.end.fill")};Button{p.command("toggle")}label:{Image(systemName:p.track.playing ? "pause.fill":"play.fill").font(.title3)};Button{p.command("next")}label:{Image(systemName:"forward.end.fill")}}.buttonStyle(.plain).disabled(p.track.source.isEmpty)}
    func time(_ seconds:Double)->String{String(format:"%d:%02d",max(0,Int(seconds))/60,max(0,Int(seconds))%60)}
}
struct Preferences:View {
    @EnvironmentObject var p:Player
    @State private var extensionID=""
    var body:some View{Form{
        Section("Reprodução"){
            Picker("Origem",selection:$p.source){ForEach(["Automática","Music","Spotify","Navegador"],id:\.self){Text($0)}}
            Text("Autorize Music e Spotify em Privacidade e Segurança → Automação. Navegadores usam a extensão opcional.").font(.caption).foregroundStyle(.secondary)
        }
        Section("Aparência e posição"){
            Picker("Tema",selection:$p.theme){ForEach(Theme.all){Text($0.name).tag($0.name)}}
            Picker("Layout",selection:$p.layout){Text("Horizontal").tag("Horizontal");Text("Vertical").tag("Vertical")}
            Picker("Posição",selection:$p.placement){ForEach(["Flutuante","Fixo à esquerda","Fixo à direita"],id:\.self){Text($0)}}
            Toggle("Exibir em todos os monitores",isOn:$p.multiple)
            Toggle("Ficar atrás das janelas",isOn:$p.behind)
            Toggle("Ocultar em tela cheia no modo fixo",isOn:$p.hideFullscreen)
            Toggle("Exibir bateria dos dispositivos compatíveis",isOn:$p.showBattery)
        }
        Section("Letras"){
            Toggle("Exibir letra sincronizada no título",isOn:$p.showLyrics)
            Toggle("Buscar letras no LRCLIB",isOn:$p.onlineLyrics)
            Text("A busca online envia título, artista, álbum e duração ao LRCLIB. Letras locais têm prioridade.").font(.caption).foregroundStyle(.secondary)
            Button("Associar arquivo .lrc à faixa atual…"){p.importLyrics()}
        }
        Section("Navegadores"){
            Text("Carregue a pasta BrowserExtension como extensão descompactada no Chrome, Edge ou Brave. Copie o ID da extensão abaixo; mantenha o .app na pasta definitiva.").font(.caption)
            TextField("ID da extensão",text:$extensionID)
            Button("Conectar extensão a este aplicativo"){do{try installBrowserHost(extensionID:extensionID);p.error="Conexão configurada. Recarregue a extensão e a aba de mídia."}catch{p.error=error.localizedDescription}}
        }
        Section("Sistema"){
            Toggle("Iniciar ao entrar no macOS",isOn:Binding(get:{p.loginEnabled},set:{p.setLogin($0)}))
            Button("Abrir pasta de dados"){do{try prepareFolder();NSWorkspace.shared.open(support)}catch{p.error=error.localizedDescription}}
            if !p.error.isEmpty{Text(p.error).font(.caption).textSelection(.enabled);Button("Limpar mensagem"){p.error=""}}
        }
    }.formStyle(.grouped).frame(minWidth:540,minHeight:600)}
}
