import Foundation
import IOKit
import IOKit.hid
import IOKit.ps
import IOBluetooth

enum DeviceKind:String,Equatable {
    case unknown,headphones,keyboard,mouse,gameController,speaker,microphone,phone,watch,computer,powerSupply
    var symbol:String {switch self {
        case .headphones:return "headphones";case .keyboard:return "keyboard";case .mouse:return "computermouse"
        case .gameController:return "gamecontroller";case .speaker:return "speaker.wave.2.fill";case .microphone:return "mic"
        case .phone:return "iphone";case .watch:return "applewatch";case .computer:return "laptopcomputer"
        case .powerSupply:return "powerplug";case .unknown:return "externaldrive"
    }}
    static func infer(_ hint:String)->DeviceKind {
        let s=hint.folding(options:[.caseInsensitive,.diacriticInsensitive],locale:Locale(identifier:"en_US_POSIX"))
        if ["keyboard","teclado","keychron","key309"].contains(where:s.contains){return .keyboard}
        if ["headphone","headset","earbud","airpod","fone"].contains(where:s.contains){return .headphones}
        if ["mouse","trackpad","pointing"].contains(where:s.contains){return .mouse}
        if ["gamepad","joystick","controller"].contains(where:s.contains){return .gameController}
        if ["speaker","loudspeaker","caixa de som"].contains(where:s.contains){return .speaker}
        if ["microphone","microfone"].contains(where:s.contains){return .microphone}
        if ["iphone","phone","smartphone"].contains(where:s.contains){return .phone}
        if ["watch","relogio"].contains(where:s.contains){return .watch}
        return .unknown
    }
    static func bluetooth(_ cod:UInt32)->DeviceKind {
        let major=(cod>>8)&31,minor=(cod>>2)&63
        switch major {
        case 1:return .computer
        case 2:return .phone
        case 4:switch minor{case 4:return .microphone;case 5:return .speaker;default:return .headphones}
        case 5:if minor&16 != 0{return .keyboard};if minor&32 != 0{return .mouse};if [1,2].contains(minor&15){return .gameController};return .unknown
        case 7:return .watch
        default:return .unknown
        }
    }
    static func hid(page:Int,usage:Int)->DeviceKind {
        guard page==1 else{return .unknown}
        switch usage{case 2:return .mouse;case 4,5:return .gameController;case 6,7:return .keyboard;default:return .unknown}
    }
}
struct Battery:Identifiable,Equatable {
    var name:String
    var percent:Int?
    var transport:String = ""
    var kind:DeviceKind = .unknown
    var parentName:String? = nil
    var id:String { Self.key(name) }
    var connectionKey:String { Self.key(parentName ?? name) }
    static func key(_ name:String)->String{name.folding(options:[.caseInsensitive,.diacriticInsensitive],locale:Locale(identifier:"en_US_POSIX")).trimmingCharacters(in:.whitespacesAndNewlines)}
    var label:String { percent.map{"\(name) \($0)%"} ?? "\(name) — bateria indisponível" }
    var shortValue:String {percent.map{"\($0)%"} ?? "—"}
    var symbol:String {(kind == .unknown ? DeviceKind.infer(name):kind).symbol}
}
func batteryPercent(_ value:Any?)->Int? {
    if let value=value as? NSNumber,CFGetTypeID(value) != CFBooleanGetTypeID(){let n=value.doubleValue;return n.isFinite && n>=0 && n<=100 ? Int(n.rounded()):nil}
    if let value=value as? String {
        let cleaned=value.trimmingCharacters(in:.whitespacesAndNewlines).replacingOccurrences(of:"%",with:"").trimmingCharacters(in:.whitespacesAndNewlines)
        if let n=Double(cleaned),n.isFinite,n>=0,n<=100{return Int(n.rounded())}
    };return nil
}
func mergedBatteries(_ groups:[[Battery]])->[Battery] {
    var result=[Battery]()
    for group in groups{for candidate in group where !candidate.name.trimmingCharacters(in:.whitespacesAndNewlines).isEmpty {
        if let i=result.firstIndex(where:{$0.id==candidate.id}) {
            if result[i].percent==nil,candidate.percent != nil{result[i].percent=candidate.percent}
            if result[i].kind == .unknown,candidate.kind != .unknown{result[i].kind=candidate.kind}
            if result[i].parentName==nil{result[i].parentName=candidate.parentName}
        }
        else{result.append(candidate)}
    }};return result.sorted{$0.name.localizedStandardCompare($1.name) == .orderedAscending}
}
// pmset's accessory power sources include audio devices that never expose HID battery properties.
func parseAccessoryPower(_ text:String)->[Battery] {
    let regex=try! NSRegularExpression(pattern:#"^\s*-\s*(.+?)\s+\(id=[^)]+\)\s*(.*)$"#)
    let percentRegex=try! NSRegularExpression(pattern:#"(?:^|\s)(\d+(?:\.\d+)?)%"#)
    var result=[Battery]()
    for line in text.components(separatedBy:.newlines){
        let ns=line as NSString;guard let m=regex.firstMatch(in:line,range:NSRange(location:0,length:ns.length))else{continue}
        let info=ns.substring(with:m.range(at:2))
        guard !info.lowercased().contains("present: false")else{continue}
        var percent:Int?
        let detail=info as NSString
        if let p=percentRegex.firstMatch(in:info,range:NSRange(location:0,length:detail.length)){percent=batteryPercent(detail.substring(with:p.range(at:1)))}
        result.append(Battery(name:ns.substring(with:m.range(at:1)),percent:percent,transport:"Acessório"))
    };return result
}
func parseBluetoothPower(_ root:Any)->[Battery] {
    guard let root=root as? [String:Any],let controllers=root["SPBluetoothDataType"] as? [[String:Any]]else{return []}
    var result=[Battery]()
    for controller in controllers {
        guard let connected=controller["device_connected"] as? [[String:Any]] else{continue}
        for entry in connected {for (name,raw) in entry {
            guard let props=raw as? [String:Any]else{continue}
            let kind=DeviceKind.infer((props["device_minorType"] as? String ?? "")+" "+name)
            var readings=[Battery]()
            for (key,suffix) in [("device_batteryLevelMain",""),("device_batteryLevel",""),("device_batteryLevelLeft"," E"),("device_batteryLevelRight"," D"),("device_batteryLevelCase"," estojo")] {
                if let percent=batteryPercent(props[key]){readings.append(Battery(name:name+suffix,percent:percent,transport:"Bluetooth",kind:kind,parentName:name))}
            }
            result+=readings.isEmpty ? [Battery(name:name,percent:nil,transport:"Bluetooth",kind:kind)]:readings
        }}
    };return mergedBatteries([result])
}
// All subprocesses are bounded and read-only. No Bluetooth addresses are persisted or transmitted.
func batteryCommand(_ executable:String,_ arguments:[String],timeout:TimeInterval=8)throws->Data {
    let process=Process();process.executableURL=URL(fileURLWithPath:executable);process.arguments=arguments
    let pipe=Pipe();process.standardOutput=pipe;process.standardError=FileHandle.nullDevice
    let semaphore=DispatchSemaphore(value:0);let lock=NSLock();var output=Data()
    try process.run()
    DispatchQueue.global(qos:.utility).async{let data=pipe.fileHandleForReading.readDataToEndOfFile();process.waitUntilExit();lock.lock();output=data;lock.unlock();semaphore.signal()}
    guard semaphore.wait(timeout:.now()+timeout) == .success else {process.terminate();throw MediaError(message:"A consulta de bateria excedeu o tempo limite.")}
    guard process.terminationStatus==0 else{throw MediaError(message:"A consulta de bateria não está disponível.")}
    lock.lock();let data=output;lock.unlock();return data
}
func registryBatteries()->[Battery] {
    var results=[Battery]()
    for cls in ["IOHIDDevice","AppleDeviceManagementHIDEventService","AppleUserHIDEventService"] {
        var iterator:io_iterator_t=0
        guard IOServiceGetMatchingServices(kIOMainPortDefault,IOServiceMatching(cls),&iterator)==KERN_SUCCESS else{continue}
        defer{IOObjectRelease(iterator)}
        while true {
            let service=IOIteratorNext(iterator);if service==0{break};defer{IOObjectRelease(service)}
            var properties:Unmanaged<CFMutableDictionary>?
            guard IORegistryEntryCreateCFProperties(service,&properties,kCFAllocatorDefault,0)==KERN_SUCCESS,let props=properties?.takeRetainedValue() as? [String:Any]else{continue}
            let nested=props["HIDEventServiceProperties"] as? [String:Any] ?? [:]
            let percent=batteryPercent(props["BatteryPercent"]) ?? batteryPercent(props["BatteryLevel"]) ?? batteryPercent(nested["BatteryPercent"])
            guard percent != nil else{continue}
            let name=(props["Product"] as? String) ?? (props["DeviceName"] as? String) ?? (nested["Product"] as? String) ?? "Dispositivo HID"
            let kind=DeviceKind.hid(page:props["PrimaryUsagePage"] as? Int ?? 0,usage:props["PrimaryUsage"] as? Int ?? 0)
            results.append(Battery(name:name,percent:percent,transport:props["Transport"] as? String ?? "HID/USB",kind:kind))
        }
    };return results
}
func normalizeHIDBattery(_ raw:Int,_ min:Int,_ max:Int)->Int? {
    guard min>=0,max>min,raw>=min,raw<=max else{return nil};return Int((Double(raw-min)*100/Double(max-min)).rounded())
}
// Only standard battery Feature elements are read. No output report, input callback or proprietary command.
func hidFeatureBatteries(readValues:Bool=true)->[Battery] {
    let manager=IOHIDManagerCreate(kCFAllocatorDefault,IOOptionBits(kIOHIDOptionsTypeNone))
    IOHIDManagerSetDeviceMatching(manager,nil)
    guard let devices=IOHIDManagerCopyDevices(manager) as? Set<IOHIDDevice>else{return []}
    var result=[Battery]()
    for device in devices {
        guard let elements=IOHIDDeviceCopyMatchingElements(device,nil,IOOptionBits(kIOHIDOptionsTypeNone)) as? [IOHIDElement]else{continue}
        let batteryElements=elements.filter {element in
            let page=IOHIDElementGetUsagePage(element),usage=IOHIDElementGetUsage(element)
            return IOHIDElementGetType(element)==kIOHIDElementTypeFeature && ((page==6 && usage==0x20) || (page==0x85 && usage==0x66))
        }
        guard !batteryElements.isEmpty else{continue}
        let name=IOHIDDeviceGetProperty(device,kIOHIDProductKey as CFString) as? String ?? "Dispositivo HID"
        let transport=IOHIDDeviceGetProperty(device,kIOHIDTransportKey as CFString) as? String ?? "USB/2,4 GHz"
        var percent:Int?
        if readValues && IOHIDDeviceOpen(device,IOOptionBits(kIOHIDOptionsTypeNone))==kIOReturnSuccess {
            defer{IOHIDDeviceClose(device,IOOptionBits(kIOHIDOptionsTypeNone))}
            for element in batteryElements {
                let min=IOHIDElementGetLogicalMin(element),max=IOHIDElementGetLogicalMax(element)
                if IOHIDElementGetUsagePage(element)==0x85 && (min != 0 || max != 100 || IOHIDElementGetUnit(element) != 0){continue}
                let value=UnsafeMutablePointer<Unmanaged<IOHIDValue>>.allocate(capacity:1);defer{value.deallocate()}
                if IOHIDDeviceGetValue(device,element,value)==kIOReturnSuccess,let normalized=normalizeHIDBattery(IOHIDValueGetIntegerValue(value.pointee.takeUnretainedValue()),min,max){percent=normalized;break}
            }
        }
        let kind=DeviceKind.hid(page:IOHIDDeviceGetProperty(device,kIOHIDPrimaryUsagePageKey as CFString) as? Int ?? 0,usage:IOHIDDeviceGetProperty(device,kIOHIDPrimaryUsageKey as CFString) as? Int ?? 0)
        result.append(Battery(name:name,percent:percent,transport:transport,kind:kind))
    };return result
}
func externalPowerBatteries()->[Battery] {
    guard let info=IOPSCopyPowerSourcesInfo()?.takeRetainedValue(),let sources=IOPSCopyPowerSourcesList(info)?.takeRetainedValue() as? [CFTypeRef]else{return []}
    return sources.compactMap{source in
        guard let props=IOPSGetPowerSourceDescription(info,source)?.takeUnretainedValue() as? [String:Any],props[kIOPSTypeKey] as? String != kIOPSInternalBatteryType,props[kIOPSIsPresentKey] as? Bool != false,let name=props[kIOPSNameKey] as? String else{return nil}
        var percent:Int?
        if let current=props[kIOPSCurrentCapacityKey] as? Int,let max=props[kIOPSMaxCapacityKey] as? Int {percent=normalizeHIDBattery(current,0,max)}
        return Battery(name:name,percent:percent,transport:"UPS/USB",kind:.powerSupply)
    }
}
func bluetoothDevices()->[IOBluetoothDevice] {(IOBluetoothDevice.pairedDevices() as? [IOBluetoothDevice]) ?? []}
func connectedBluetoothBatteries()->[Battery] {
    bluetoothDevices().filter{$0.isConnected()}.compactMap{device in
        guard let name=device.name,!name.isEmpty else{return nil}
        return Battery(name:name,percent:nil,transport:"Bluetooth",kind:DeviceKind.bluetooth(device.classOfDevice))
    }
}
func fastBatteries()throws->[Battery] {
    var groups=[[Battery]]();var readable=false
    if let data=try? batteryCommand("/usr/bin/pmset",["-g","accps"],timeout:3),let text=String(data:data,encoding:.utf8){readable=true;groups.append(parseAccessoryPower(text))}
    groups.append(registryBatteries());groups.append(externalPowerBatteries());groups.append(connectedBluetoothBatteries());groups.append(hidFeatureBatteries(readValues:false))
    let result=mergedBatteries(groups)
    guard readable || !result.isEmpty else{throw MediaError(message:"Consulta rápida de bateria indisponível.")}
    return result
}
func detailedBatteries()->[Battery] {
    var groups=[hidFeatureBatteries()]
    if let data=try? batteryCommand("/usr/sbin/system_profiler",["SPBluetoothDataType","-json"],timeout:12),let root=try? JSONSerialization.jsonObject(with:data){groups.append(parseBluetoothPower(root))}
    return mergedBatteries(groups)
}
func visibleBatteries(fast:[Battery],details:[Battery])->[Battery] {
    let connected=Set(fast.map(\.connectionKey))
    let currentDetails=details.filter{connected.contains($0.connectionKey)}
    let splitParents=Set(currentDetails.filter{$0.parentName != nil && $0.id != $0.connectionKey}.map(\.connectionKey))
    return mergedBatteries([fast,currentDetails]).filter{$0.percent != nil || !splitParents.contains($0.id)}
}
func batteries()throws->[Battery] {let fast=try fastBatteries();return visibleBatteries(fast:fast,details:detailedBatteries())}
