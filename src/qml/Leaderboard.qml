import QtQuick
import qs.Commons
import qs.Commons as Commons
import qs.Ui

// Full parallel leaderboard with user highlight, search, contest scores, and per-task view.
Column {
  id: root

  property var service: null
  property string query: ""
  property bool showPerTask: false

  readonly property color fg: Commons.Color.foreground
  readonly property color dimFg: Qt.rgba(fg.r, fg.g, fg.b, 0.62)
  readonly property color accent: Commons.Color.accent
  readonly property color urgent: Commons.Color.urgent

  readonly property var lb: root.service && root.service.leaderboard ? root.service.leaderboard : ({ contests: [], problems: [], rows: [] })
  readonly property var contests: Array.isArray(lb.contests) ? lb.contests : []
  readonly property var problems: Array.isArray(lb.problems) ? lb.problems : []
  readonly property var allRows: Array.isArray(lb.rows) ? lb.rows : []

  readonly property var filteredRows: {
    var q = query.trim().toLowerCase()
    if (q === "") return allRows
    var out = []
    for (var i = 0; i < allRows.length; i++) {
      if (String(allRows[i].name || "").toLowerCase().indexOf(q) !== -1)
        out.push(allRows[i])
    }
    return out
  }

  function jumpToMe() {
    for (var i = 0; i < filteredRows.length; i++) {
      if (filteredRows[i].is_user) {
        tableList.positionViewAtIndex(i, ListView.Center)
        break
      }
    }
  }

  spacing: Style.space(8)

  Row {
    width: parent.width
    spacing: Style.space(8)

    TextField {
      width: Style.space(240)
      placeholderText: "Фильтр участников по ФИО..."
      foreground: root.fg
      accent: root.accent
      onTextChanged: root.query = text
    }

    Button {
      text: "Найти меня"
      bordered: true
      fontSize: Style.font.caption
      foreground: root.fg
      accent: root.accent
      onClicked: root.jumpToMe()
    }

    Button {
      text: root.showPerTask ? "Режим: По задачам" : "Режим: По контестам"
      selected: root.showPerTask
      bordered: true
      fontSize: Style.font.caption
      foreground: root.fg
      accent: root.accent
      onClicked: root.showPerTask = !root.showPerTask
    }

    Text {
      anchors.verticalCenter: parent.verticalCenter
      text: "Участников: " + root.filteredRows.length
      textFormat: Text.PlainText
      font.family: Style.font.family
      font.pixelSize: Style.font.caption
      color: root.dimFg
    }
  }

  // Table header
  BorderSurface {
    width: parent.width
    height: Style.space(30)
    radius: Style.cornerRadius
    color: Style.normalFillFor(root.fg, root.accent)
    borderSpec: Border.controlSpec("normal", root.fg, root.accent)

    Row {
      anchors.fill: parent
      anchors.leftMargin: Style.space(8)
      anchors.rightMargin: Style.space(8)
      spacing: Style.space(6)

      Text {
        width: Style.space(58)
        anchors.verticalCenter: parent.verticalCenter
        text: "Место"
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
        font.bold: true
        color: root.dimFg
      }
      Text {
        width: Style.space(210)
        anchors.verticalCenter: parent.verticalCenter
        text: "ФИО"
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
        font.bold: true
        color: root.dimFg
      }
      Text {
        width: Style.space(58)
        anchors.verticalCenter: parent.verticalCenter
        text: "Баллы"
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
        font.bold: true
        color: root.dimFg
      }
      Text {
        width: parent.width - Style.space(58) - Style.space(210) - Style.space(58) - Style.space(18)
        anchors.verticalCenter: parent.verticalCenter
        text: root.showPerTask ? "Баллы по отдельным задачам (контест / задача)" : "Баллы по контестам (и дорешка)"
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
        font.bold: true
        color: root.dimFg
        elide: Text.ElideRight
      }
    }
  }

  ListView {
    id: tableList
    width: parent.width
    height: parent.height - Style.space(76)
    clip: true
    spacing: Style.space(4)
    boundsBehavior: Flickable.StopAtBounds
    model: root.filteredRows

    delegate: BorderSurface {
      id: rowCard
      required property var modelData
      readonly property var r: modelData
      width: tableList.width
      height: Style.space(34)
      radius: Style.cornerRadius
      color: r.is_user
        ? Style.selectedFillFor(root.fg, root.accent)
        : Style.normalFillFor(root.fg, root.accent)
      borderSpec: Border.controlSpec(r.is_user ? "selected" : "normal", root.fg, root.accent)

      Row {
        anchors.fill: parent
        anchors.leftMargin: Style.space(8)
        anchors.rightMargin: Style.space(8)
        spacing: Style.space(6)

        Text {
          width: Style.space(58)
          anchors.verticalCenter: parent.verticalCenter
          text: "#" + r.place
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
          font.bold: r.is_user
          color: r.is_user ? root.accent : root.fg
        }

        Text {
          width: Style.space(210)
          anchors.verticalCenter: parent.verticalCenter
          elide: Text.ElideRight
          text: r.name
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
          font.bold: r.is_user
          color: r.is_user ? root.accent : root.fg
        }

        Text {
          width: Style.space(58)
          anchors.verticalCenter: parent.verticalCenter
          text: String(r.score) + (r.total_solved > r.score ? (" (" + r.total_solved + ")") : "")
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
          font.bold: true
          color: r.is_user ? root.accent : root.fg
        }

        // Per-contest or per-task cells
        Flickable {
          width: parent.width - Style.space(58) - Style.space(210) - Style.space(58) - Style.space(18)
          height: parent.height
          contentWidth: cellsRow.implicitWidth
          clip: true
          interactive: contentWidth > width
          boundsBehavior: Flickable.StopAtBounds

          Row {
            id: cellsRow
            anchors.verticalCenter: parent.verticalCenter
            spacing: Style.space(4)

            // Contest summary mode
            Repeater {
              model: !rowCard.r.is_user && root.showPerTask ? [] : (root.showPerTask ? [] : (rowCard.r.contest_scores || []))
              Rectangle {
                required property var modelData
                width: Style.space(34)
                height: Style.space(22)
                radius: 3
                color: modelData.has_data
                  ? (modelData.score > 0 ? Qt.rgba(root.accent.r, root.accent.g, root.accent.b, 0.22) : Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.07))
                  : "transparent"
                border.width: 1
                border.color: Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.14)

                Text {
                  anchors.centerIn: parent
                  text: modelData.has_data ? String(modelData.score) : "—"
                  textFormat: Text.PlainText
                  font.family: Style.font.family
                  font.pixelSize: Style.font.caption
                  color: modelData.score > 0 ? root.fg : root.dimFg
                }
              }
            }

            // Per-task cells mode
            Repeater {
              model: root.showPerTask ? (rowCard.r.task_cells || []) : []
              Rectangle {
                required property var modelData
                width: Style.space(24)
                height: Style.space(22)
                radius: 3
                color: {
                  if (modelData.st === "solved") return Qt.rgba(root.accent.r, root.accent.g, root.accent.b, 0.32)
                  if (modelData.st === "upsolved") return Qt.rgba(root.accent.r, root.accent.g, root.accent.b, 0.18)
                  if (modelData.st === "partial") return Qt.rgba(root.accent.r, root.accent.g, root.accent.b, 0.20)
                  if (modelData.st === "attempted") return Qt.rgba(root.urgent.r, root.urgent.g, root.urgent.b, 0.22)
                  return Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.05)
                }
                Text {
                  anchors.centerIn: parent
                  text: String(modelData.s || "·")
                  textFormat: Text.PlainText
                  font.family: Style.font.family
                  font.pixelSize: Math.max(9, Style.font.caption - 1)
                  color: modelData.st === "attempted" ? root.urgent : (modelData.st === "no_data" || modelData.st === "unattempted" ? root.dimFg : root.fg)
                }
              }
            }
          }
        }
      }
    }
  }
}
