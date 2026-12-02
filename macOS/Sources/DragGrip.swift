import SwiftUI
import AppKit
struct DragGrip:NSViewRepresentable {
    var onDrag:()->Void
    func makeNSView(context:Context)->GripView{let view=GripView();view.onDrag=onDrag;return view}
    func updateNSView(_ view:GripView,context:Context){view.onDrag=onDrag}
}
final class GripView:NSView {
    var onDrag:(()->Void)?
    override var mouseDownCanMoveWindow:Bool{false}
    override func resetCursorRects(){addCursorRect(bounds,cursor:.openHand)}
    override func draw(_ dirtyRect:NSRect){
        NSColor.white.withAlphaComponent(0.35).setFill()
        NSBezierPath(roundedRect:NSRect(x:bounds.midX-16,y:bounds.midY-1.5,width:32,height:3),xRadius:1.5,yRadius:1.5).fill()
    }
    override func mouseDown(with event:NSEvent){guard let window else{return};onDrag?();window.performDrag(with:event)}
}
