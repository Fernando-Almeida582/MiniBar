import SwiftUI
struct DeviceBatteryGrid:View {
    let devices:[Battery]
    let status:String
    var body:some View {
        Group{
            if devices.isEmpty{Text(status).font(.caption2).foregroundStyle(.secondary).lineLimit(1).frame(height:22)}
            else{
                DeviceBatteryLayout{
                    ForEach(devices){device in
                        HStack(spacing:6){Image(systemName:device.symbol).font(.system(size:13));Text(device.shortValue).font(.system(size:11,weight:.medium,design:.monospaced))}
                            .frame(width:68,height:22)
                            .foregroundStyle(.primary.opacity(device.percent == nil ? 0.65:0.95))
                            .help("\(device.label)\n\(device.transport)")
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
