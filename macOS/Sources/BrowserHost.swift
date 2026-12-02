import Foundation
// Native Messaging uses a separate process. The extension never receives filesystem access.
func readExactly(_ count:Int)->Data? {
    var data=Data();while data.count<count{let part=FileHandle.standardInput.readData(ofLength:count-data.count);if part.isEmpty{return nil};data.append(part)};return data
}
func browserHost()throws {
    try prepareFolder()
    while let header=readExactly(4) {
        let length=header.enumerated().reduce(UInt32(0)){$0 | UInt32($1.element) << (8*$1.offset)}
        guard length>0,length<=1024*1024,let data=readExactly(Int(length))else{return}
        guard let incoming=try? JSONDecoder().decode(Track.self,from:data),incoming.source=="Browser",incoming.title.utf8.count<8192 else{continue}
        var track=incoming;track.updated=Date().timeIntervalSince1970
        try JSONEncoder().encode(track).write(to:support.appendingPathComponent("browser.json"),options:.atomic)
        let commandURL=support.appendingPathComponent("command.json")
        var result=[String:Any]()
        if let data=try? Data(contentsOf:commandURL),let command=try? JSONDecoder().decode(BrowserCommand.self,from:data){
            result["command"]=try JSONSerialization.jsonObject(with:JSONEncoder().encode(command));try? FileManager.default.removeItem(at:commandURL)
        }
        let response=try JSONSerialization.data(withJSONObject:result);var count=UInt32(response.count).littleEndian
        FileHandle.standardOutput.write(Data(bytes:&count,count:4));FileHandle.standardOutput.write(response)
    }
}
enum BrowserTarget:String,CaseIterable,Identifiable {
    case brave="Brave",chrome="Chrome",edge="Edge",chromium="Chromium"
    var id:String{rawValue}
    var folder:String{switch self{case .brave:return "BraveSoftware/Brave-Browser";case .chrome:return "Google/Chrome";case .edge:return "Microsoft Edge";case .chromium:return "Chromium"}}
}
func installBrowserHost(extensionID:String,browser:BrowserTarget)throws {
    guard extensionID.count==32,extensionID.allSatisfy({("a"..."p").contains(String($0))})else{throw MediaError(message:"Informe o ID de 32 letras da extensão em chrome://extensions (ou a página equivalente do navegador).")}
    guard Bundle.main.bundleURL.pathExtension=="app",let exe=Bundle.main.executableURL else{throw MediaError(message:"Execute o aplicativo dentro do pacote .app.")}
    guard !exe.path.contains("/AppTranslocation/") else{throw MediaError(message:"Mova MiniBar.app para Aplicativos, encerre e reabra por essa pasta. Depois conecte a extensão novamente; o macOS está executando esta cópia em um caminho temporário.")}
    try prepareFolder()
    let launcher=support.appendingPathComponent("browser-host.sh")
    func quote(_ s:String)->String{"'"+s.replacingOccurrences(of:"'",with:"'\\''")+"'"}
    try ("#!/bin/sh\nexec "+quote(exe.path)+" --browser-host\n").write(to:launcher,atomically:true,encoding:.utf8)
    try FileManager.default.setAttributes([.posixPermissions:0o700],ofItemAtPath:launcher.path)
    let json:[String:Any]=["name":"br.com.fhcalmeida.minibar","description":"MiniBar browser media bridge","path":launcher.path,"type":"stdio","allowed_origins":["chrome-extension://\(extensionID)/"]]
    let data=try JSONSerialization.data(withJSONObject:json,options:[.prettyPrinted,.sortedKeys])
    let appSupport=FileManager.default.urls(for:.applicationSupportDirectory,in:.userDomainMask)[0]
    let browserRoot=appSupport.appendingPathComponent(browser.folder)
    guard FileManager.default.fileExists(atPath:browserRoot.path) else{throw MediaError(message:"O perfil do \(browser.rawValue) não foi encontrado nesta conta. Abra esse navegador primeiro ou selecione o navegador correto.")}
    let dir=browserRoot.appendingPathComponent("NativeMessagingHosts")
    do {
        try FileManager.default.createDirectory(at:dir,withIntermediateDirectories:true)
        try data.write(to:dir.appendingPathComponent("br.com.fhcalmeida.minibar.json"),options:.atomic)
    }catch{throw MediaError(message:"Não foi possível configurar o \(browser.rawValue): \(error.localizedDescription). Pasta: \(dir.path)")}
}
