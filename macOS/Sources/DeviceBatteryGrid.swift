import SwiftUI
struct DeviceBatteryGrid:View {
    let devices:[Battery]
    let status:String
    @State private var hoveredDevice: Battery.ID?
    @State private var gridHeight: CGFloat = 0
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
                            .accessibilityElement(children:.ignore).accessibilityLabel(device.name)
                            .accessibilityValue(device.percent.map{"\($0) por cento"} ?? "Bateria indisponível")
                    }
                }
            }
        }
        .background {
            GeometryReader { grid in
                Color.clear.preference(key: BatteryGridHeight.self, value: grid.size.height)
            }
        }
        .onPreferenceChange(BatteryGridHeight.self) { gridHeight = $0 }
        .overlay(alignment: .bottom) {
            if let device = devices.first(where: { $0.id == hoveredDevice }) {
                VStack(spacing: 3) {
                    Text(device.name).font(.caption.bold())
                    Text(device.percent.map { "\($0)% de bateria" } ?? "Bateria indisponível")
                        .font(.caption2)
                }
                .multilineTextAlignment(.center)
                .fixedSize(horizontal: false, vertical: true)
                .padding(8)
                .frame(maxWidth: 166)
                .foregroundStyle(.white)
                .background(Color.black.opacity(0.93), in: RoundedRectangle(cornerRadius: 7))
                .offset(y: -gridHeight - 4)
                .allowsHitTesting(false)
                .accessibilityHidden(true)
            }
        }
    }
}

private struct BatteryGridHeight: PreferenceKey {
    static let defaultValue: CGFloat = 0
    static func reduce(value: inout CGFloat, nextValue: () -> CGFloat) { value = nextValue() }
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
