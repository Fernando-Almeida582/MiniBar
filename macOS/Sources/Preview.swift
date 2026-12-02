import AppKit
import SwiftUI
@MainActor func renderWidgetPreviews(to directory:URL)throws {
    let domain="MiniBar.Preview.\(UUID().uuidString)"
    let defaults=UserDefaults(suiteName:domain)!
    defer{defaults.removePersistentDomain(forName:domain)}
    let player=Player(defaults:defaults)
    player.track=Track(source:"Music",title:"Uma música para acompanhar",artist:"Nome do artista",duration:238,position:87,playing:true)
    player.battery=[Battery(name:"Fone Bluetooth",percent:50)]
    let image=NSImage(size:NSSize(width:256,height:256));image.lockFocus()
    let frame=NSRect(x:0,y:0,width:256,height:256)
    NSGradient(starting:.systemIndigo,ending:.systemTeal)?.draw(in:frame,angle:45)
    let symbol=NSImage(systemSymbolName:"music.note",accessibilityDescription:nil)!
    NSColor.white.set();symbol.draw(in:NSRect(x:74,y:64,width:108,height:128))
    image.unlockFocus();player.artwork=image
    try FileManager.default.createDirectory(at:directory,withIntermediateDirectories:true)
    for (name,vertical,compact,expanded) in [("compacto-horizontal",false,true,false),("compacto-vertical",true,true,false),("compacto-expandido",false,true,true),("padrao",false,false,true),("horizontal-capa-paisagem-compacto",false,true,true),("horizontal-capa-paisagem-padrao",false,false,true),("dois-dispositivos-horizontal",false,true,true),("dois-dispositivos-vertical",true,true,true),("seis-dispositivos-vertical",true,true,true),("dois-dispositivos-claro",false,true,true)] {
        player.theme=name.contains("claro") ? "Claro":"Escuro"
        if name.contains("dispositivos") {
            player.battery=[Battery(name:"Fone Bluetooth",percent:50,kind:.headphones),Battery(name:"Teclado Bluetooth",percent:nil,kind:.keyboard)]
            if name.contains("seis"){player.battery += [Battery(name:"Mouse",percent:75,kind:.mouse),Battery(name:"Controle",percent:30,kind:.gameController),Battery(name:"Caixa",percent:80,kind:.speaker),Battery(name:"Telefone",percent:90,kind:.phone)]}
        }else{player.battery=[Battery(name:"Fone Bluetooth",percent:50,kind:.headphones)]}
        if name.contains("paisagem") {
            let wide=NSImage(size:NSSize(width:640,height:360));wide.lockFocus();NSColor.red.setFill();NSBezierPath(rect:NSRect(x:0,y:0,width:640,height:360)).fill();wide.unlockFocus()
            player.artwork=wide;player.track.title="Um título longo de vídeo para testar que a capa não invade o texto"
        }else{player.artwork=image}
        player.layout=vertical ? "Vertical":"Horizontal";player.compact=compact;player.expanded=expanded
        let size=widgetSize(vertical:vertical,compact:compact,expanded:expanded,titleWidth:470,availableWidth:1920,batteryCount:player.battery.count,showBattery:player.showBattery)
        let view=NSHostingView(rootView:Widget().environmentObject(player).frame(width:size.width,height:size.height))
        view.frame=NSRect(origin:.zero,size:size)
        let window=NSWindow(contentRect:NSRect(x:-10000,y:-10000,width:size.width,height:size.height),styleMask:.borderless,backing:.buffered,defer:false)
        window.isOpaque=false;window.backgroundColor = .clear;window.contentView=view
        view.layoutSubtreeIfNeeded();view.displayIfNeeded()
        guard let bitmap=view.bitmapImageRepForCachingDisplay(in:view.bounds)else{throw MediaError(message:"Não foi possível preparar a prévia.")}
        view.cacheDisplay(in:view.bounds,to:bitmap)
        if let snapshot=bitmap.representation(using:.png,properties:[:]){try snapshot.write(to:directory.appendingPathComponent(name+".png"))}
        if name.contains("paisagem") {
            let limit=(CGFloat(compact ? 10:14)+horizontalArtworkSize(compact:compact))*CGFloat(bitmap.pixelsWide)/size.width
            var count=0
            for y in 0..<bitmap.pixelsHigh{for x in 0..<bitmap.pixelsWide{
                guard let color=bitmap.colorAt(x:x,y:y)?.usingColorSpace(.deviceRGB)else{continue}
                if color.redComponent>0.65 && color.redComponent-max(color.greenComponent,color.blueComponent)>0.35 && color.alphaComponent>0.9 {
                    count+=1
                    if CGFloat(x)>limit{throw MediaError(message:"A capa retangular ultrapassou a área reservada à imagem: \(name).")}
                }
            }}
            if count==0{throw MediaError(message:"A capa de teste não foi renderizada: \(name).")}
            print("Recorte da capa retangular: \(name) OK")
        }
        guard let data=bitmap.representation(using:.png,properties:[:])else{throw MediaError(message:"Não foi possível renderizar o widget.")}
        try data.write(to:directory.appendingPathComponent(name+".png"))
    }
}

@MainActor func verifyWidgetWindowReuse()throws {
    let domain="MiniBar.WindowTest.\(UUID().uuidString)"
    let defaults=UserDefaults(suiteName:domain)!
    defer{defaults.removePersistentDomain(forName:domain)}
    let player=Player(defaults:defaults)
    let controller=AppDelegate(player:player);controller.offscreenValidation=true
    player.onLayout={[weak controller] in controller?.rebuild()}
    controller.rebuild();defer{controller.panels.forEach{$0.close()}}
    guard let original=controller.panels.first else{throw MediaError(message:"Nenhum monitor disponível para testar o widget.")}
    let anchor=CGPoint(x:original.frame.maxX,y:original.frame.maxY)
    for _ in 0..<20 {
        player.expanded.toggle()
        guard controller.panels.first===original else{throw MediaError(message:"A janela foi recriada ao alternar os controles.")}
        guard original.frame.maxX==anchor.x,original.frame.maxY==anchor.y else{throw MediaError(message:"A âncora do botão mudou.")}
        let expected=widgetSize(vertical:false,compact:true,expanded:player.expanded,titleWidth:470,availableWidth:original.screen?.visibleFrame.width ?? 1920)
        guard original.frame.size==expected else{throw MediaError(message:"Dimensões inconsistentes ao alternar os controles.")}
    }
    player.layout="Vertical"
    player.battery=(0..<6).map{Battery(name:"Dispositivo \($0)",percent:50,kind:.headphones)}
    let verticalSize=widgetSize(vertical:true,compact:true,expanded:true,titleWidth:470,availableWidth:original.screen?.visibleFrame.width ?? 1920,batteryCount:6)
    guard original.frame.size==verticalSize else{throw MediaError(message:"A janela não acomodou todas as linhas de dispositivos.")}
    player.layout="Horizontal";player.compact=false;player.expandedWidth=1100;controller.resize(1100)
    player.expandedWidth=470;controller.resize(470)
    let narrowSize=widgetSize(vertical:false,compact:false,expanded:true,titleWidth:470,availableWidth:original.screen?.visibleFrame.width ?? 1920,batteryCount:6)
    guard original.frame.size==narrowSize else{throw MediaError(message:"As linhas foram cortadas ao reduzir a largura.")}
    player.expanded=false
    guard controller.panels.first === original,
          original.frame.height == 124,
          original.frame.width == narrowSize.width else {
        throw MediaError(message: "Recolher no modo Grande deve preservar a janela e a largura.")
    }
    player.expanded=true
    guard original.frame.size == narrowSize else {
        throw MediaError(message: "Expandir deve restaurar o modo Grande.")
    }
}
