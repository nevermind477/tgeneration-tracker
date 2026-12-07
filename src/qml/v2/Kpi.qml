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
  color: Commons.Color.lighter_background
  border.width: 1
  border.color: Commons.Color.muted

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
