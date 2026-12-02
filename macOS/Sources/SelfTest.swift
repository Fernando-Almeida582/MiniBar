import Foundation
func selfTest()throws {
    func check(_ value:Bool,_ name:String)throws{if !value{throw MediaError(message:"Teste falhou: "+name)}}
    let lines=parseLRC("[offset:500]\n[00:01.50][00:03.00]Primeiro verso\n[01:02.25]Segundo verso\n[ar:Artista]")
    try check(lines.count==3 && lines[0].time==1 && lines[1].time==2.5 && lines[2].time==61.75,"LRC, múltiplas marcas e offset")
    try check(parseLRC("Texto sem marcação").isEmpty,"LRC inválido")
    try check(Theme.all.count==11 && Set(Theme.all.map(\.name)).count==11,"11 temas")
    let track=Track(source:"Browser",title:"Música",artist:"Artista",duration:200,position:12,playing:true,tabID:5,updated:1)
    let data=try JSONEncoder().encode(track);try check(try JSONDecoder().decode(Track.self,from:data)==track,"Protocolo navegador")
    try check(track.localKey.count==64,"Chave local segura")
    var paused = track
    paused.playing = false
    var otherTab = paused
    otherTab.tabID = 8
    let spotify = Track(source: "Spotify", title: "Outra música")
    try check(selectMedia([otherTab, spotify, paused], current: track, preferredApp: nil).tabID == 5,
              "Pausar preserva a aba atual, inclusive entre faixas com o mesmo título")
    try check(selectMedia([otherTab, spotify, paused], current: track, preferredApp: appID("Spotify")) == spotify,
              "Trocar para outro aplicativo seleciona sua faixa pausada")
    otherTab.playing = true
    try check(selectMedia([spotify, paused, otherTab], current: track, preferredApp: appID("Spotify")) == otherTab,
              "Reprodução ativa tem prioridade sobre mídia pausada")
    try check(selectMedia([paused, spotify], current: spotify, preferredApp: nil) == spotify,
              "Pausar preserva a mídia do aplicativo")
    let command=BrowserCommand(action:"seek",position:23,tabID:5)
    try check(try JSONDecoder().decode(BrowserCommand.self,from:JSONEncoder().encode(command)).position==23,"Protocolo de comandos")
    let accessory=parseAccessoryPower("Now drawing from 'AC Power'\n -Headset Teste (id=123)\t50%; discharging present: true\n -Ausente (id=456)\t90%; present: false\n -Sem Leitura (id=789)\t(no estimate); present: true")
    try check(accessory.count==2 && accessory[0].percent==50 && accessory[1].percent==nil,"Acessórios de áudio e estado presente")
    let bluetooth:[String:Any] = ["SPBluetoothDataType":[["device_connected":[["Headset Teste":["device_minorType":"Headphones"]],["Fone Duplo":["device_batteryLevelLeft":"0%","device_batteryLevelRight":"75%","device_batteryLevelCase":"100%"]]],"device_not_connected":[["Teclado Antigo":["device_batteryLevelMain":"90%"]]]]]]
    let bt=parseBluetoothPower(bluetooth)
    try check(bt.count==4 && !bt.contains{$0.name=="Teclado Antigo"},"Somente Bluetooth conectado e baterias por lado")
    let combined=mergedBatteries([accessory,bt,[Battery(name:"HEADSET TESTE",percent:nil)]])
    try check(combined.filter{$0.id=="headset teste"}.count==1 && combined.first{$0.id=="headset teste"}?.percent==50,"Deduplicação sem perder porcentagem")
    try check(batteryPercent("0%")==0 && batteryPercent("100 %")==100 && batteryPercent("101%")==nil && batteryPercent(true)==nil,"Percentuais válidos e zero real")
    try check(normalizeHIDBattery(128,0,255)==50 && normalizeHIDBattery(256,0,255)==nil && normalizeHIDBattery(1,1,1)==nil,"HID USB/2,4 GHz: escala e limites")
    try check(Battery(name:"Mouse",percent:nil).label.contains("indisponível") && Battery(name:"Mouse",percent:0).label=="Mouse 0%","Sem leitura difere de bateria vazia")
    var seek=SeekInteraction()
    seek.move(20,duration:100);seek.move(30,duration:100)
    try check(seek.position(5,duration:100)==30 && seek.pending==nil,"Arraste não volta com a atualização do player")
    try check(seek.commit()==30 && seek.commit()==nil && seek.position(5,duration:100)==30,"Um comando ao soltar e prévia até confirmação")
    seek.acknowledge(31);try check(seek.pending==nil,"Confirmação da minutagem")
    seek.move(200,duration:100);try check(seek.commit()==100,"Limite da duração")
    seek.reset();try check(!seek.dragging && seek.pending==nil,"Troca de faixa cancela o arraste")
    try check(mediaTime(3661)=="1:01:01" && mediaTime(.nan)=="0:00","Rótulos de tempo")
    let compactH=widgetSize(vertical:false,compact:true,expanded:false,titleWidth:1000,availableWidth:1920)
    let compactV=widgetSize(vertical:true,compact:true,expanded:false,titleWidth:1000,availableWidth:1920)
    let expanded=widgetSize(vertical:true,compact:true,expanded:true,titleWidth:1000,availableWidth:1920)
    try check(compactH.width==300 && compactV.width==168 && expanded.height>compactV.height,"Tamanhos compactos independem do comprimento do título")
    try check(widgetSize(vertical:false,compact:false,expanded:false,titleWidth:1100,availableWidth:800).width==772,"Widget respeita monitor menor")
    let oldFrame=CGRect(x:600,y:400,width:360,height:180)
    let smallFrame=widgetFrameKeepingTopRight(oldFrame,size:CGSize(width:300,height:96),visible:CGRect(x:0,y:0,width:1920,height:1080))
    let restoredFrame=widgetFrameKeepingTopRight(smallFrame,size:oldFrame.size,visible:CGRect(x:0,y:0,width:1920,height:1080))
    try check(smallFrame.maxX==oldFrame.maxX && smallFrame.maxY==oldFrame.maxY && restoredFrame==oldFrame,"Expandir e recolher mantém o botão e a âncora no mesmo lugar")
    let clampedFrame=widgetFrameKeepingTopRight(CGRect(x:-900,y:1800,width:360,height:180),size:CGSize(width:300,height:96),visible:CGRect(x:0,y:0,width:1920,height:1080))
    try check(CGRect(x:0,y:0,width:1920,height:1080).contains(clampedFrame),"Posições de monitor antigo são recuperadas dentro da área útil")
    try MainActor.assumeIsolated {
        let domain="MiniBar.StartupTest.\(UUID().uuidString)";let settings=UserDefaults(suiteName:domain)!
        defer{settings.removePersistentDomain(forName:domain)}
        settings.set(false,forKey:"compact");settings.set("Vertical",forKey:"layout")
        settings.set("Ambos",forKey:"presentation")
        let player=Player(defaults:settings)
        try check(player.compact && player.expanded && player.layout=="Horizontal","Sempre inicia no horizontal compacto expandido")
        try check(player.presentation=="Ambos","Preserva a preferência de barra de menus")
        var layouts=0;player.onLayout={layouts+=1}
        for _ in 0..<20{player.expanded.toggle()}
        try check(layouts==20 && player.expanded,"Vinte alternâncias consecutivas são processadas")
    }
    try check(DeviceKind.bluetooth(0x0540) == .keyboard && DeviceKind.bluetooth(0x0580) == .mouse && DeviceKind.bluetooth(0x0418) == .headphones,"Classificação Bluetooth: teclado, mouse e fone")
    try check(DeviceKind.hid(page:1,usage:6) == .keyboard && DeviceKind.hid(page:1,usage:5) == .gameController,"Ícones HID por tipo")
    let enriched=mergedBatteries([[Battery(name:"Headset Teste",percent:50)],[Battery(name:"Headset Teste",percent:nil,transport:"Bluetooth",kind:.headphones)]])
    try check(enriched[0].symbol=="headphones" && enriched[0].percent==50,"Metadados enriquecem o ícone sem apagar a bateria")
    let stale=[Battery(name:"Fone desconectado",percent:70,transport:"Bluetooth",kind:.headphones),Battery(name:"Mouse removido",percent:80,transport:"USB",kind:.mouse)]
    try check(visibleBatteries(fast:[],details:stale).isEmpty,"Cache detalhado não mantém aparelhos desconectados")
    let active=[Battery(name:"Teclado",percent:nil,transport:"Bluetooth",kind:.keyboard),Battery(name:"Headset Teste",percent:50,kind:.headphones)]
    try check(visibleBatteries(fast:active,details:[]).count==2 && active[0].shortValue=="—","Todos os aparelhos são mostrados; leitura ausente não vira zero")
    try check(batteryGridRows(count:2,contentWidth:148)==1 && batteryGridRows(count:6,contentWidth:148)==3,"Dispositivos quebram em linhas sem contador +1")
    let two=widgetSize(vertical:true,compact:true,expanded:true,titleWidth:470,availableWidth:1920,batteryCount:2)
    let six=widgetSize(vertical:true,compact:true,expanded:true,titleWidth:470,availableWidth:1920,batteryCount:6)
    try check(six.height==two.height+56,"Janela cresce para acomodar todos os dispositivos")
}
