import AppKit
let args=CommandLine.arguments
let source=NSImage(contentsOfFile:args[1])!
var body=Data()
for (code,size) in [("icp4",16),("icp5",32),("icp6",64),("ic07",128),("ic08",256),("ic09",512),("ic10",1024)] {
    let rep=NSBitmapImageRep(bitmapDataPlanes:nil,pixelsWide:size,pixelsHigh:size,bitsPerSample:8,samplesPerPixel:4,hasAlpha:true,isPlanar:false,colorSpaceName:.deviceRGB,bytesPerRow:0,bitsPerPixel:0)!
    NSGraphicsContext.saveGraphicsState();NSGraphicsContext.current=NSGraphicsContext(bitmapImageRep:rep)
    NSGraphicsContext.current?.imageInterpolation = .high
    source.draw(in:NSRect(x:0,y:0,width:size,height:size));NSGraphicsContext.restoreGraphicsState()
    let png=rep.representation(using:.png,properties:[:])!
    body.append(Data(code.utf8));var length=UInt32(png.count+8).bigEndian
    body.append(Data(bytes:&length,count:4));body.append(png)
}
var data=Data("icns".utf8);var length=UInt32(body.count+8).bigEndian
data.append(Data(bytes:&length,count:4));data.append(body)
try data.write(to:URL(fileURLWithPath:args[2]))
