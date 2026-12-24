import QtQuick
import qs.Commons
import qs.Commons as Commons

Rectangle {
  id: root
  property string label: ""
  property string value: ""
  property string subtext: ""
  property color valueColor: Color.foreground
  implicitHeight: Style.space(62)
  radius: Style.cornerRadius
  color: Util.alpha(Color.foreground, 0.08)
  border.width: 1
  border.color: Util.alpha(Color.foreground, 0.16)

  Column {
    anchors.centerIn: parent
    width: parent.width - Style.space(12)
    spacing: Style.space(2)
    Text {
      width: parent.width
      horizontalAlignment: Text.AlignHCenter
      elide: Text.ElideRight
      text: root.label
      color: Color.muted
      font.family: Style.font.family
      font.pixelSize: Style.font.caption
      font.bold: true
    }
    Text {
      width: parent.width
      horizontalAlignment: Text.AlignHCenter
      elide: Text.ElideRight
      text: root.value
      color: root.valueColor
      font.family: Style.font.family
      font.pixelSize: Style.font.title
      font.bold: true
    }
    Text {
      visible: root.subtext !== ""
      width: parent.width
      horizontalAlignment: Text.AlignHCenter
      elide: Text.ElideRight
      text: root.subtext
      color: Color.muted
      font.family: Style.font.family
      font.pixelSize: Style.font.caption
    }
  }
}
