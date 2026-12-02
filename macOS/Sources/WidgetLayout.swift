import Foundation
func widgetSize(vertical:Bool,compact:Bool,expanded:Bool,titleWidth:CGFloat,availableWidth:CGFloat)->CGSize {
    let width:CGFloat=compact ? (vertical ? 168:(expanded ? 360:300)):(vertical ? 240:titleWidth)
    let height:CGFloat=compact ? (vertical ? (expanded ? 340:232):(expanded ? 180:96)):(vertical ? 350:186)
    return CGSize(width:min(width,max(140,availableWidth-28)),height:height)
}

// Keep the expand button at the same screen coordinates while changing widget size.
func widgetFrameKeepingTopRight(_ previous:CGRect,size:CGSize,visible:CGRect)->CGRect {
    let width=min(size.width,visible.width),height=min(size.height,visible.height)
    let x=max(visible.minX,min(previous.maxX-width,visible.maxX-width))
    let y=max(visible.minY,min(previous.maxY-height,visible.maxY-height))
    return CGRect(x:x,y:y,width:width,height:height)
}
