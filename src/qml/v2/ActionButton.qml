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
  color: mouse.containsMouse ? Commons.Color.accent : Commons.Color.lighter_background
  border.width: 1
  border.color: Commons.Color.muted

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
