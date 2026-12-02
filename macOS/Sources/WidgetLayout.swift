import Foundation
func widgetSize(vertical:Bool,compact:Bool,expanded:Bool,titleWidth:CGFloat,availableWidth:CGFloat,batteryCount:Int=1,showBattery:Bool=true)->CGSize {
    let width:CGFloat=compact ? (vertical ? 168:(expanded ? 360:300)):(vertical ? 240:titleWidth)
    let height:CGFloat=compact ? (vertical ? (expanded ? 340:232):(expanded ? 180:108)):(vertical ? (expanded ? 350:232):(expanded ? 186:124))
    let constrainedWidth=min(width,max(140,availableWidth-28))
    let contentWidth=constrainedWidth-(compact ? 20:28)
    let rows=batteryGridRows(count:batteryCount,contentWidth:contentWidth)
    let extra=showBattery && expanded ? CGFloat(max(0,rows-1))*28:0
    return CGSize(width:constrainedWidth,height:height+extra)
}

// Keep the expand button at the same screen coordinates while changing widget size.
func widgetFrameKeepingTopRight(_ previous:CGRect,size:CGSize,visible:CGRect)->CGRect {
    let width=min(size.width,visible.width),height=min(size.height,visible.height)
    let x=max(visible.minX,min(previous.maxX-width,visible.maxX-width))
    let y=max(visible.minY,min(previous.maxY-height,visible.maxY-height))
    return CGRect(x:x,y:y,width:width,height:height)
}

func batteryGridRows(count:Int,contentWidth:CGFloat)->Int {
    let columns=batteryGridColumns(contentWidth:contentWidth)
    return max(1,(count+columns-1)/columns)
}

func batteryGridColumns(contentWidth:CGFloat)->Int{max(1,Int((contentWidth+8)/76))}

func horizontalArtworkSize(compact: Bool) -> CGFloat {
    compact ? 56 : 64
}
