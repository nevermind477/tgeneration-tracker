import QtQuick
import qs.Commons
import qs.Commons as Commons
import qs.Ui

// Minimalist theme-aware surface card used across popup and expanded views.
BorderSurface {
  id: root

  property color fillColor: Style.normalFillFor(Commons.Color.popups.text, Commons.Color.accent)
  property color borderTint: Commons.Color.popups.text
  property int padding: Style.space(10)
  property alias spacing: inner.spacing
  default property alias content: inner.children

  color: fillColor
  radius: Style.cornerRadius
  borderSpec: Border.controlSpec("normal", borderTint, Commons.Color.accent)

  implicitHeight: inner.implicitHeight + padding * 2
  implicitWidth: inner.implicitWidth + padding * 2

  Column {
    id: inner
    anchors.fill: parent
    anchors.margins: root.padding
    spacing: Style.space(4)
  }
}
