import Foundation
func widgetSize(vertical:Bool,compact:Bool,expanded:Bool,titleWidth:CGFloat,availableWidth:CGFloat)->CGSize {
    let width:CGFloat=compact ? (vertical ? 168:(expanded ? 360:300)):(vertical ? 240:titleWidth)
    let height:CGFloat=compact ? (vertical ? (expanded ? 340:232):(expanded ? 180:96)):(vertical ? 350:186)
    return CGSize(width:min(width,max(140,availableWidth-28)),height:height)
}
