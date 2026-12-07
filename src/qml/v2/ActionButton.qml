import QtQuick
import qs.Commons
import qs.Commons as Commons

Rectangle {
  id: root
  property string label: ""
  signal clicked()
  implicitWidth: Math.max(88, textItem.implicitWidth + Style.space(20))
  implicitHeight: Style.space(30)
  radius: Style.cornerRadius
  color: mouse.containsMouse ? Commons.Color.accent : Util.alpha(Commons.Color.foreground, 0.08)
  border.width: 1
  border.color: Util.alpha(Commons.Color.foreground, 0.16)

  Text {
    id: textItem
    anchors.centerIn: parent
    text: root.label
    color: mouse.containsMouse ? Commons.Color.background : Commons.Color.foreground
    font.family: Style.font.family
    font.pixelSize: Style.font.bodySmall
    font.bold: true
  }

  MouseArea {
    id: mouse
    anchors.fill: parent
    hoverEnabled: true
    cursorShape: Qt.PointingHandCursor
    onClicked: root.clicked()
  }
}
