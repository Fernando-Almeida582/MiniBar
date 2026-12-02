import SwiftUI
import AppKit
struct Theme:Identifiable {
 let name:String;let bg:UInt32;let fg:UInt32;let accent:UInt32
 var id:String{name}
 static let all:[Theme]=[
Theme(name:"Padrão (transparente)",bg:0x1B222C,fg:0xFFFFFF,accent:0x8BB8E8),
Theme(name:"Escuro",bg:0x1B222C,fg:0xF1F5FA,accent:0x7AB1E8),
Theme(name:"Claro",bg:0xF2F5F9,fg:0x132033,accent:0x3268A8),
Theme(name:"Neon",bg:0x101122,fg:0xEDFFFC,accent:0x9A83FF),
Theme(name:"Pôr do sol",bg:0x371D27,fg:0xFFF3E8,accent:0xFF925C),
Theme(name:"Oceano",bg:0x0D293D,fg:0xE8FAFF,accent:0x6DCCFF),
Theme(name:"Floresta",bg:0x172D22,fg:0xF0F9E9,accent:0x83CC7A),
Theme(name:"Púrpura",bg:0x2D1F40,fg:0xF9EFFF,accent:0xC195FD),
Theme(name:"Rubi",bg:0x3B1927,fg:0xFFF1F6,accent:0xF27F9E),
Theme(name:"Alto contraste",bg:0x000000,fg:0xFFFFFF,accent:0xFFFF00),
Theme(name:"Adaptativo",bg:0x1B222C,fg:0xF9FAFC,accent:0x7AB1E8)
 ]
}
func rgb(_ hex:UInt32)->Color {Color(red:Double((hex>>16)&255)/255,green:Double((hex>>8)&255)/255,blue:Double(hex&255)/255)}
func artworkColor(_ image:NSImage?)->Color {
 guard let image,let tiff=image.tiffRepresentation,let rep=NSBitmapImageRep(data:tiff)else{return rgb(0x1B222C)}
 var r=0.0,g=0.0,b=0.0,n=0.0
 for y in stride(from:0,to:rep.pixelsHigh,by:max(1,rep.pixelsHigh/24)){for x in stride(from:0,to:rep.pixelsWide,by:max(1,rep.pixelsWide/24)){if let c=rep.colorAt(x:x,y:y)?.usingColorSpace(.deviceRGB){r+=c.redComponent;g+=c.greenComponent;b+=c.blueComponent;n+=1}}}
 return n>0 ? Color(red:0.07+r/n*0.25,green:0.07+g/n*0.25,blue:0.07+b/n*0.25):rgb(0x1B222C)
}
