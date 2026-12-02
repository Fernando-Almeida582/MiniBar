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
    let command=BrowserCommand(action:"seek",position:23,tabID:5)
    try check(try JSONDecoder().decode(BrowserCommand.self,from:JSONEncoder().encode(command)).position==23,"Protocolo de comandos")
}
