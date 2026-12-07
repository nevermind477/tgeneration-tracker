import QtQuick
import qs.Commons
import qs.Commons as Commons

Rectangle {
  id: root
  property string label: ""
  property bool active: false
  signal clicked()
  implicitWidth: Math.max(88, textItem.implicitWidth + Style.space(20))
  implicitHeight: Style.space(30)
  radius: Style.cornerRadius
  color: active || mouse.containsMouse ? Color.accent : Util.alpha(Color.foreground, 0.08)
  border.width: 1
  border.color: Util.alpha(Color.foreground, 0.16)

  Text {
    id: textItem
    anchors.centerIn: parent
    text: root.label
    color: active || mouse.containsMouse ? Color.background : Color.foreground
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
