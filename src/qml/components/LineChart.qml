import QtQuick
import qs.Commons
import qs.Commons as Commons

// Lightweight Canvas chart for points/rank over time and daily solved bars.
Item {
  id: root

  property string title: ""
  property var series: [] // [{ date: "YYYY-MM-DD", value: number }]
  property bool invertY: false // true for rank (lower number is better/higher)
  property bool barMode: false
  property string emptyText: "Недостаточно исторических данных"

  readonly property color fg: Commons.Color.popups.text
  readonly property color accent: Commons.Color.accent

  onSeriesChanged: canvas.requestPaint()
  onAccentChanged: canvas.requestPaint()
  onFgChanged: canvas.requestPaint()

  implicitHeight: Style.space(135)

  Column {
    anchors.fill: parent
    spacing: Style.space(6)

    Row {
      width: parent.width
      Text {
        text: root.title
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
        font.bold: true
        color: Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.7)
      }
    }

    Item {
      width: parent.width
      height: parent.height - Style.space(22)

      Text {
        anchors.centerIn: parent
        visible: !root.series || root.series.length < (root.barMode ? 1 : 2)
        text: root.emptyText
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.bodySmall
        color: Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.5)
        horizontalAlignment: Text.AlignHCenter
        wrapMode: Text.WordWrap
        width: parent.width - Style.space(16)
      }

      Canvas {
        id: canvas
        anchors.fill: parent
        visible: root.series && root.series.length >= (root.barMode ? 1 : 2)
        onPaint: {
          var ctx = getContext("2d")
          ctx.clearRect(0, 0, width, height)
          var data = root.series || []
          if (data.length === 0) return

          var padL = 34, padR = 10, padT = 8, padB = 18
          var w = Math.max(10, width - padL - padR)
          var h = Math.max(10, height - padT - padB)

          var minV = Number(data[0].value)
          var maxV = Number(data[0].value)
          for (var i = 1; i < data.length; i++) {
            var val = Number(data[i].value)
            if (val < minV) minV = val
            if (val > maxV) maxV = val
          }
          if (root.barMode && minV > 0) minV = 0
          if (maxV === minV) {
            maxV += 1
            if (!root.barMode) minV = Math.max(0, minV - 1)
          }

          // Subtle baseline & mid grid lines
          ctx.strokeStyle = Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.12)
          ctx.lineWidth = 1
          for (var g = 0; g <= 2; g++) {
            var gy = padT + (h * g) / 2
            ctx.beginPath()
            ctx.moveTo(padL, gy)
            ctx.lineTo(padL + w, gy)
            ctx.stroke()
          }

          // Y-axis labels
          ctx.fillStyle = Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.55)
          ctx.font = Style.font.caption + "px " + Style.font.family
          ctx.textAlign = "right"
          ctx.fillText(String(root.invertY ? minV : maxV), padL - 4, padT + 8)
          ctx.fillText(String(root.invertY ? maxV : minV), padL - 4, padT + h)

          function yFor(v) {
            var t = (v - minV) / (maxV - minV)
            if (root.invertY) return padT + t * h
            return padT + (1 - t) * h
          }

          if (root.barMode) {
            var step = w / data.length
            var bw = Math.max(4, Math.min(20, step * 0.65))
            ctx.fillStyle = root.accent
            for (var b = 0; b < data.length; b++) {
              var bx = padL + b * step + (step - bw) / 2
              var by = yFor(Number(data[b].value))
              var bh = Math.max(2, padT + h - by)
              ctx.fillRect(bx, by, bw, bh)
            }
          } else {
            ctx.strokeStyle = root.accent
            ctx.lineWidth = 2
            ctx.beginPath()
            for (var p = 0; p < data.length; p++) {
              var px = padL + (data.length === 1 ? w / 2 : (p * w) / (data.length - 1))
              var py = yFor(Number(data[p].value))
              if (p === 0) ctx.moveTo(px, py)
              else ctx.lineTo(px, py)
            }
            ctx.stroke()

            // Data dots
            ctx.fillStyle = root.accent
            for (var d = 0; d < data.length; d++) {
              var dx = padL + (data.length === 1 ? w / 2 : (d * w) / (data.length - 1))
              var dy = yFor(Number(data[d].value))
              ctx.beginPath()
              ctx.arc(dx, dy, 3, 0, Math.PI * 2)
              ctx.fill()
            }
          }

          // First & last date labels
          ctx.fillStyle = Qt.rgba(root.fg.r, root.fg.g, root.fg.b, 0.55)
          ctx.textAlign = "left"
          ctx.fillText(String(data[0].date || "").slice(5), padL, padT + h + 13)
          if (data.length > 1) {
            ctx.textAlign = "right"
            ctx.fillText(String(data[data.length - 1].date || "").slice(5), padL + w, padT + h + 13)
          }
        }
      }
    }
  }
}
