import SwiftUI
struct DeviceBatteryGrid:View {
    let devices:[Battery]
    let status:String
    @State private var hoveredDevice: Battery.ID?
    var body:some View {
        Group{
            if devices.isEmpty{Text(status).font(.caption2).opacity(0.65).lineLimit(1).frame(height:22)}
            else{
                DeviceBatteryLayout{
                    ForEach(devices){device in
                        HStack(spacing:6){Image(systemName:device.symbol).font(.system(size:13));Text(device.shortValue).font(.system(size:11,weight:.medium,design:.monospaced))}
                            .frame(width:68,height:22)
                            .opacity(device.percent == nil ? 0.65:0.95)
                            .contentShape(Rectangle())
                            .onHover { inside in
                                if inside { hoveredDevice = device.id }
                                else if hoveredDevice == device.id { hoveredDevice = nil }
                            }
                            .overlay(alignment: .bottom) {
                                if hoveredDevice == device.id {
                                    VStack(spacing: 3) {
                                        Text(device.name).font(.caption.bold())
                                        Text(device.percent.map { "\($0)% de bateria" } ?? "Bateria indisponível")
                                            .font(.caption2)
                                    }
                                    .multilineTextAlignment(.center)
                                    .frame(maxWidth: 150)
                                    .fixedSize(horizontal: true, vertical: false)
                                    .padding(8)
                                    .foregroundStyle(.white)
                                    .background(Color.black.opacity(0.93), in: RoundedRectangle(cornerRadius: 7))
                                    .alignmentGuide(.bottom) { $0[.bottom] + 26 }
                                    .allowsHitTesting(false)
                                    .accessibilityHidden(true)
                                }
                            }
                            .zIndex(hoveredDevice == device.id ? 1 : 0)
                            .accessibilityElement(children:.ignore).accessibilityLabel(device.name)
                            .accessibilityValue(device.percent.map{"\($0) por cento"} ?? "Bateria indisponível")
                    }
                }
            }
        }
    }
}

struct DeviceBatteryLayout:Layout {
    func sizeThatFits(proposal:ProposedViewSize,subviews:Subviews,cache:inout ())->CGSize {
        let width=proposal.width ?? CGFloat(subviews.count)*76
        let rows=batteryGridRows(count:subviews.count,contentWidth:width)
        return CGSize(width:width,height:CGFloat(rows)*22+CGFloat(max(0,rows-1))*6)
    }
    func placeSubviews(in bounds:CGRect,proposal:ProposedViewSize,subviews:Subviews,cache:inout ()) {
        let columns=batteryGridColumns(contentWidth:bounds.width)
        for i in subviews.indices {
            let row=i/columns,column=i%columns
            let count=min(columns,subviews.count-row*columns)
            let rowWidth=CGFloat(count)*68+CGFloat(max(0,count-1))*8
            subviews[i].place(at:CGPoint(x:bounds.midX-rowWidth/2+CGFloat(column)*76,y:bounds.minY+CGFloat(row)*28),anchor:.topLeading,proposal:ProposedViewSize(width:68,height:22))
        }
    }
}
