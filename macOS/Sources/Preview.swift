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
    for (name,vertical,compact,expanded) in [("compacto-horizontal",false,true,false),("compacto-vertical",true,true,false),("compacto-expandido",false,true,true),("padrao",false,false,true)] {
        player.layout=vertical ? "Vertical":"Horizontal";player.compact=compact;player.expanded=expanded
        let size=widgetSize(vertical:vertical,compact:compact,expanded:expanded,titleWidth:470,availableWidth:1920)
        let view=NSHostingView(rootView:Widget().environmentObject(player).frame(width:size.width,height:size.height))
        view.frame=NSRect(origin:.zero,size:size)
        let window=NSWindow(contentRect:NSRect(x:-10000,y:-10000,width:size.width,height:size.height),styleMask:.borderless,backing:.buffered,defer:false)
        window.isOpaque=false;window.backgroundColor = .clear;window.contentView=view
        view.layoutSubtreeIfNeeded();view.displayIfNeeded()
        guard let bitmap=view.bitmapImageRepForCachingDisplay(in:view.bounds)else{throw MediaError(message:"Não foi possível preparar a prévia.")}
        view.cacheDisplay(in:view.bounds,to:bitmap)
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
}
