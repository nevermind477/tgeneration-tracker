import QtQuick
import qs.Commons

// GitHub-style activity grid: 7 rows (Mon..Sun) x N week columns.
Item {
  id: root
  property var weeks: []
  property int maxWeeks: 0
  property int cellSize: 12
  property int gap: 2
  property bool showHover: false
  property string hoverText: ""
  signal daySelected(string date)

  readonly property var visibleWeeks: maxWeeks > 0
    ? weeks.slice(Math.max(0, weeks.length - maxWeeks)) : weeks
  readonly property int columns: visibleWeeks.length
  implicitWidth: columns * cellSize + Math.max(0, columns - 1) * gap
  implicitHeight: 16 + 7 * cellSize + 6 * gap + (showHover ? Style.space(20) : 0)
  width: implicitWidth
  height: implicitHeight

  readonly property var monthLabels: buildMonthLabels()
  readonly property var monthNames: ["янв", "фев", "мар", "апр", "май", "июн",
    "июл", "авг", "сен", "окт", "ноя", "дек"]

  function buildMonthLabels() {
    var labels = []
    var lastMonth = -1
    for (var w = 0; w < visibleWeeks.length; w++) {
      var days = visibleWeeks[w].days || []
      for (var d = 0; d < days.length; d++) {
        if (!days[d].in_range) continue
        var date = new Date(String(days[d].date) + "T00:00:00")
        if (isNaN(date.getTime())) break
        var month = date.getMonth()
        if (month !== lastMonth) {
          labels[w] = monthNames[month]
          lastMonth = month
        }
        break
      }
    }
    return labels
  }

  function levelColor(level, inRange) {
    if (!inRange) return "transparent"
    if (level <= 0) return Util.alpha(Color.foreground, 0.06)
    var alphas = [0, 0.28, 0.5, 0.72, 1.0]
    return Util.alpha(Color.accent, alphas[Math.min(4, level)])
  }

  Row {
    id: months
    spacing: root.gap
    Repeater {
      model: root.visibleWeeks
      Item {
        required property int index
        width: root.cellSize
        height: 14
        Text {
          text: root.monthLabels[index] || ""
          visible: text !== ""
          color: Color.muted
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          width: root.cellSize * 4
        }
      }
    }
  }

  Column {
    id: grid
    anchors.top: months.bottom
    spacing: root.gap
    Row {
      spacing: root.gap
      Repeater {
        model: root.visibleWeeks
        Column {
          required property var modelData
          spacing: root.gap
          Repeater {
            model: modelData.days
            Rectangle {
              required property var modelData
              width: root.cellSize
              height: root.cellSize
              radius: 2
              color: root.levelColor(modelData.level, modelData.in_range)

              border.width: modelData.is_today ? 1 : 0
              border.color: Util.alpha(Color.foreground, 0.55)
              MouseArea {
                anchors.fill: parent
                hoverEnabled: true
                cursorShape: Qt.PointingHandCursor
                onEntered: root.hoverText = modelData.date + ": " + modelData.count + " solved"
                onExited: root.hoverText = ""
                onClicked: root.daySelected(modelData.date)
              }
            }
          }
        }
      }
    }
  }

  Text {
    visible: root.showHover
    anchors.top: grid.bottom
    anchors.topMargin: Style.space(4)
    text: root.hoverText !== "" ? root.hoverText : " "
    color: Color.muted
    font.family: Style.font.family
    font.pixelSize: Style.font.caption
  }
}
