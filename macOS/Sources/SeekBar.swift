import SwiftUI
import AppKit

struct SeekInteraction {
    private(set) var preview:Double?
    private(set) var pending:Double?
    var dragging:Bool{preview != nil}
    func position(_ actual:Double,duration:Double)->Double{Self.clamp(preview ?? pending ?? actual,duration)}
    static func clamp(_ value:Double,_ duration:Double)->Double {guard value.isFinite,duration.isFinite,duration>0 else{return 0};return max(0,min(value,duration))}
    mutating func move(_ value:Double,duration:Double){preview=Self.clamp(value,duration);pending=nil}
    mutating func commit()->Double?{guard let target=preview else{return nil};preview=nil;pending=target;return target}
    mutating func acknowledge(_ actual:Double){if let pending,abs(actual-pending)<3{self.pending=nil}}
    mutating func reset(){preview=nil;pending=nil}
    mutating func expire(){pending=nil}
}
func mediaTime(_ seconds:Double)->String {
    guard seconds.isFinite,seconds>=0,seconds<Double(Int.max) else{return "0:00"}
    let t=Int(seconds)
    return t>=3600 ? String(format:"%d:%02d:%02d",t/3600,(t/60)%60,t%60):String(format:"%d:%02d",t/60,t%60)
}
struct SeekBar:View {
    @EnvironmentObject var p:Player
    @State private var seek=SeekInteraction()
    @State private var hovered=false
    @State private var cursorPushed=false
    @FocusState private var focused:Bool
    var duration:Double{p.track.duration.isFinite ? max(0,p.track.duration):0}
    var position:Double{seek.position(p.track.position,duration:duration)}
    var accent:Color{rgb(p.selectedTheme.accent)}
    var body:some View {
        VStack(spacing:0){
            GeometryReader{geometry in
                let width=max(1,geometry.size.width)
                let ratio=duration>0 ? position/duration:0
                ZStack(alignment:.leading){
                    Capsule().fill(.white.opacity(0.18)).frame(height:6)
                    Capsule().fill(accent).frame(width:max(0,width*ratio),height:6)
                    Circle().fill(.white).shadow(color:.black.opacity(0.25),radius:3,y:1)
                        .frame(width:seek.dragging || hovered ? 16:12,height:seek.dragging || hovered ? 16:12)
                        .offset(x:max(0,min(width-16,(width-16)*ratio)))
                }.frame(height:30).contentShape(Rectangle())
                    .gesture(DragGesture(minimumDistance:0).onChanged{event in
                        focused=true;seek.move(event.location.x/width*duration,duration:duration)
                    }.onEnded{event in
                        seek.move(event.location.x/width*duration,duration:duration)
                        if let target=seek.commit(){p.command("seek",target)}
                    })
            }.frame(height:30)
                .focusable().focused($focused)
                .onKeyPress(.leftArrow){step(-5);return .handled}
                .onKeyPress(.rightArrow){step(5);return .handled}
                .accessibilityElement(children:.ignore)
                .accessibilityLabel("Posição da reprodução")
                .accessibilityValue("\(mediaTime(position)) de \(mediaTime(duration))")
                .accessibilityAdjustableAction{direction in step(direction == .increment ? 5:-5)}
                .onHover{inside in hovered=inside;updateCursor(inside)}
                .onDisappear{updateCursor(false)}
                .help("Clique ou arraste para avançar ou voltar. Setas do teclado: 5 segundos.")
            HStack{Text(mediaTime(position));Spacer();if seek.dragging{Text("Solte para ir até este ponto").transition(.opacity)};Spacer();Text(mediaTime(duration))}
                .font(.system(size:10,weight:.medium,design:.monospaced)).opacity(0.8)
        }.onChange(of:p.track.key){_,_ in seek.reset()}
            .onChange(of:p.track.position){_,value in seek.acknowledge(value)}
            .task(id:seek.pending){guard seek.pending != nil else{return};try? await Task.sleep(for:.seconds(3));if !Task.isCancelled{seek.expire()}}
    }
    func step(_ delta:Double){seek.move(position+delta,duration:duration);if let target=seek.commit(){p.command("seek",target)}}
    func updateCursor(_ inside:Bool){if inside && !cursorPushed{NSCursor.pointingHand.push();cursorPushed=true}else if !inside && cursorPushed{NSCursor.pop();cursorPushed=false}}
}
struct MediaLink<Content:View>:View {
    let enabled:Bool
    let accent:Color
    let action:()->Void
    @ViewBuilder let content:()->Content
    @State private var hovered=false
    @State private var cursorPushed=false
    var body:some View {
        Button(action:action){content().contentShape(RoundedRectangle(cornerRadius:9))}
            .buttonStyle(.plain).disabled(!enabled)
            .background(accent.opacity(hovered ? 0.15:0),in:RoundedRectangle(cornerRadius:9))
            .overlay{RoundedRectangle(cornerRadius:9).strokeBorder(accent.opacity(hovered ? 0.5:0),lineWidth:1).allowsHitTesting(false)}
            .animation(.easeOut(duration:0.12),value:hovered)
            .onHover{inside in hovered=inside && enabled;updateCursor(hovered)}
            .onChange(of:enabled){_,enabled in if !enabled{hovered=false;updateCursor(false)}}
            .onDisappear{updateCursor(false)}
            .accessibilityHint("Abre o aplicativo ou a aba que está reproduzindo esta mídia")
    }
    func updateCursor(_ inside:Bool){if inside && !cursorPushed{NSCursor.pointingHand.push();cursorPushed=true}else if !inside && cursorPushed{NSCursor.pop();cursorPushed=false}}
}

struct ExpandControl:View {
    let expanded:Bool
    let accent:Color
    let action:()->Void
    @State private var hovered=false
    @State private var cursorPushed=false
    var body:some View {
        Button(action:action){
            Image(systemName:expanded ? "chevron.up":"chevron.down")
                .font(.system(size:11,weight:.bold))
                .frame(width:28,height:22).contentShape(RoundedRectangle(cornerRadius:7))
        }.buttonStyle(.plain)
            .background(accent.opacity(hovered ? 0.24:0.07),in:RoundedRectangle(cornerRadius:7))
            .overlay{RoundedRectangle(cornerRadius:7).strokeBorder(accent.opacity(hovered ? 0.65:0.12))}
            .animation(.easeOut(duration:0.12),value:hovered)
            .onHover{inside in hovered=inside;updateCursor(inside)}
            .onDisappear{updateCursor(false)}
            .accessibilityLabel(expanded ? "Recolher controles":"Expandir controles")
            .accessibilityValue(expanded ? "Expandido":"Recolhido")
            .help(expanded ? "Recolher controles":"Expandir controles")
    }
    func updateCursor(_ inside:Bool){
        if inside && !cursorPushed{NSCursor.pointingHand.push();cursorPushed=true}
        else if !inside && cursorPushed{NSCursor.pop();cursorPushed=false}
    }
}
