import QtQuick
import qs.Commons
import qs.Commons as Commons

Rectangle {
  id: root
  property string label: ""
  property string value: ""
  property color valueColor: Commons.Color.foreground
  implicitHeight: Style.space(62)
  radius: Style.cornerRadius
  color: Util.alpha(Commons.Color.foreground, 0.08)
  border.width: 1
  border.color: Util.alpha(Commons.Color.foreground, 0.16)

  Column {
    anchors.centerIn: parent
    spacing: Style.space(2)
    Text {
      text: root.label
      color: Commons.Color.muted
      font.family: Style.font.family
      font.pixelSize: Style.font.caption
      font.bold: true
    }
    Text {
      text: root.value
      color: root.valueColor
      font.family: Style.font.family
      font.pixelSize: Style.font.title
      font.bold: true
    }
  }
}
