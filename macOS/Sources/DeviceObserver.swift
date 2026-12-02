import Foundation
import IOBluetooth
import IOKit.ps
// Subscribe only to connection and power state changes; no discovery, pairing or input monitoring.
@MainActor final class DeviceObserver:NSObject {
    var onChange:(()->Void)?
    private var connect:IOBluetoothUserNotification?
    private var disconnect=[IOBluetoothUserNotification]()
    private var powerSource:CFRunLoopSource?
    func start(){
        connect=IOBluetoothDevice.register(forConnectNotifications:self,selector:#selector(changed(_:device:)))
        watchDisconnects()
        let context=Unmanaged.passUnretained(self).toOpaque()
        if let source=IOPSNotificationCreateRunLoopSource({context in
            guard let context else{return}
            let observer=Unmanaged<DeviceObserver>.fromOpaque(context).takeUnretainedValue()
            DispatchQueue.main.async{observer.onChange?()}
        },context)?.takeRetainedValue(){powerSource=source;CFRunLoopAddSource(CFRunLoopGetMain(),source,.commonModes)}
    }
    private func watchDisconnects(){
        disconnect.forEach{$0.unregister()};disconnect=[]
        for device in bluetoothDevices() where device.isConnected(){
            if let notice=device.register(forDisconnectNotification:self,selector:#selector(changed(_:device:))){disconnect.append(notice)}
        }
    }
    @objc private func changed(_ notification:IOBluetoothUserNotification,device:IOBluetoothDevice){
        DispatchQueue.main.async{[weak self] in self?.watchDisconnects();self?.onChange?()}
    }
    func stop(){
        connect?.unregister();connect=nil;disconnect.forEach{$0.unregister()};disconnect=[]
        if let powerSource{CFRunLoopRemoveSource(CFRunLoopGetMain(),powerSource,.commonModes)};powerSource=nil
    }
}
