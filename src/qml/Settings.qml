import QtQuick
import qs.Commons
import qs.Commons as Commons
import qs.Ui
import "components"

// Settings tab inside ExpandedWindow: student profile, parallel selection,
// refresh interval, heatmap thresholds, notifications, view mode, cache & metadata.
Flickable {
  id: root

  property var service: null

  readonly property color fg: Commons.Color.foreground
  readonly property color dimFg: Qt.rgba(fg.r, fg.g, fg.b, 0.62)
  readonly property color accent: Commons.Color.accent
  readonly property color urgent: Commons.Color.urgent

  property string draftCourse: "c2026"
  property string draftFilter: "c2026"
  property var pendingCandidate: null
  property string statusNotice: ""

  function syncFromService() {
    if (!service || !service.settings) return
    var s = service.settings
    draftCourse = s.course_id || "c2026"
    draftFilter = s.filter_tag || draftCourse
    nameInput.text = s.student_name || ""
    intervalInput.text = String(s.refresh_interval_minutes || 15)
    var th = Array.isArray(s.heatmap_thresholds) && s.heatmap_thresholds.length === 4
      ? s.heatmap_thresholds : [1, 2, 4, 6]
    t1Input.text = String(th[0])
    t2Input.text = String(th[1])
    t3Input.text = String(th[2])
    t4Input.text = String(th[3])
  }

  Component.onCompleted: syncFromService()

  Connections {
    target: root.service
    function onStateUpdated() { root.syncFromService() }
    function onActionCompleted(kind, ok, msg) {
      if (kind === "settings") root.statusNotice = ok ? "Настройки сохранены" : msg
      else if (kind === "clear-cache") root.statusNotice = "Кэш очищен и данные обновлены"
      else if (kind === "confirm" && ok) {
        root.pendingCandidate = null
        root.statusNotice = "Профиль ученика обновлён"
      }
    }
    function onSearchCompleted(ok, err) {
      if (ok && root.service && root.service.searchMatches.length === 1)
        root.pendingCandidate = root.service.searchMatches[0]
    }
  }

  contentHeight: col.implicitHeight + Style.space(16)
  clip: true
  boundsBehavior: Flickable.StopAtBounds

  Column {
    id: col
    width: root.width
    spacing: Style.space(12)

    // Profile & parallel section
    StatCard {
      width: parent.width
      spacing: Style.space(8)

      Text {
        text: "ПРОФИЛЬ УЧЕНИКА И ПАРАЛЛЕЛЬ"
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
        font.bold: true
        color: root.dimFg
      }

      Row {
        width: parent.width
        spacing: Style.space(10)

        Column {
          width: (parent.width - Style.space(10)) / 2
          spacing: Style.space(4)
          Text {
            text: "ФИО"
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            color: root.dimFg
          }
          TextField {
            id: nameInput
            width: parent.width
            placeholderText: "Например: Тимофей Вилков"
            foreground: root.fg
            accent: root.accent
          }
        }

        Dropdown {
          width: (parent.width - Style.space(10)) / 2
          label: "Учебная параллель"
          value: root.draftCourse
          foreground: root.fg
          background: Commons.Color.popups.background
          accent: root.accent
          options: {
            var list = root.service && Array.isArray(root.service.courses) ? root.service.courses : []
            var out = []
            for (var i = 0; i < list.length; i++)
              out.push({ value: list[i].id, label: list[i].name + " (" + list[i].id + ")" })
            return out
          }
          onChanged: function(v) {
            root.draftCourse = v
            root.draftFilter = v
            root.pendingCandidate = null
          }
        }
      }

      Row {
        width: parent.width
        spacing: Style.space(8)

        Button {
          text: root.service && root.service.searching ? "Поиск..." : "Проверить и выбрать ученика"
          bordered: true
          foreground: root.fg
          accent: root.accent
          onClicked: {
            root.pendingCandidate = null
            if (root.service)
              root.service.searchStudent(root.draftCourse, root.draftFilter || root.draftCourse, nameInput.text, false)
          }
        }

        Text {
          visible: root.service && root.service.searchError !== ""
          anchors.verticalCenter: parent.verticalCenter
          text: root.service ? root.service.searchError : ""
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          color: root.urgent
        }
      }

      // Confirmation / match picker
      Column {
        width: parent.width
        spacing: Style.space(6)
        visible: root.pendingCandidate !== null || (root.service && root.service.searchMatches.length > 0)

        StatCard {
          visible: root.pendingCandidate !== null
          width: parent.width
          fillColor: Style.selectedFillFor(root.fg, root.accent)

          Text {
            text: root.pendingCandidate
              ? ("Найдено: " + root.pendingCandidate.name + " • #" + root.pendingCandidate.place + " • " + root.pendingCandidate.score + " б.")
              : ""
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.bodySmall
            font.bold: true
            color: root.fg
          }
          Row {
            spacing: Style.space(8)
            Button {
              text: "Подтвердить и сохранить"
              selected: true
              bordered: true
              foreground: root.fg
              accent: root.accent
              onClicked: {
                if (root.service && root.pendingCandidate)
                  root.service.confirmStudent(root.draftCourse, root.draftFilter || root.draftCourse, root.pendingCandidate.name)
              }
            }
            Button {
              text: "Отмена"
              foreground: root.fg
              onClicked: root.pendingCandidate = null
            }
          }
        }

        Repeater {
          model: root.pendingCandidate === null && root.service ? root.service.searchMatches.slice(0, 6) : []
          Button {
            required property var modelData
            width: parent.width
            leftAlign: true
            bordered: true
            foreground: root.fg
            accent: root.accent
            text: modelData.name + " (#" + modelData.place + ", " + modelData.score + " б.)"
            onClicked: root.pendingCandidate = modelData
          }
        }
      }
    }

    // Behavior & Appearance section
    StatCard {
      width: parent.width
      spacing: Style.space(8)

      Text {
        text: "ОБНОВЛЕНИЕ, КАЛЕНДАРЬ И УВЕДОМЛЕНИЯ"
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
        font.bold: true
        color: root.dimFg
      }

      Row {
        width: parent.width
        spacing: Style.space(12)

        Column {
          width: Style.space(190)
          spacing: Style.space(4)
          Text {
            text: "Интервал обновления (мин.)"
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            color: root.dimFg
          }
          TextField {
            id: intervalInput
            width: parent.width
            foreground: root.fg
            accent: root.accent
          }
        }

        Column {
          width: parent.width - Style.space(202)
          spacing: Style.space(4)
          Text {
            text: "Пороги интенсивности heatmap (ур. 1 / 2 / 3 / 4)"
            textFormat: Text.PlainText
            font.family: Style.font.family
            font.pixelSize: Style.font.caption
            color: root.dimFg
          }
          Row {
            spacing: Style.space(6)
            TextField { id: t1Input; width: Style.space(52); foreground: root.fg; accent: root.accent }
            TextField { id: t2Input; width: Style.space(52); foreground: root.fg; accent: root.accent }
            TextField { id: t3Input; width: Style.space(52); foreground: root.fg; accent: root.accent }
            TextField { id: t4Input; width: Style.space(52); foreground: root.fg; accent: root.accent }
          }
        }
      }

      Row {
        width: parent.width
        spacing: Style.space(12)

        Text {
          width: parent.width - notifSwitch.width - Style.space(12)
          anchors.verticalCenter: parent.verticalCenter
          text: "Уведомления о новых решённых задачах и изменении места"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
          color: root.fg
        }

        ToggleSwitch {
          id: notifSwitch
          checked: root.service && root.service.settings ? root.service.settings.notifications_enabled !== false : true
          foreground: root.fg
          accent: root.accent
          onToggled: {
            if (root.service)
              root.service.updateSettings({ notifications_enabled: !checked }, false)
          }
        }
      }

      Row {
        width: parent.width
        spacing: Style.space(12)

        Text {
          width: parent.width - viewModeRow.width - Style.space(12)
          anchors.verticalCenter: parent.verticalCenter
          text: "Режим по умолчанию при нажатии на иконку в панели"
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.bodySmall
          color: root.fg
        }

        Row {
          id: viewModeRow
          spacing: Style.space(6)
          Button {
            text: "Компактный"
            selected: !root.service || !root.service.settings || root.service.settings.default_view_mode !== "expanded"
            bordered: true
            fontSize: Style.font.caption
            foreground: root.fg
            accent: root.accent
            onClicked: if (root.service) root.service.updateSettings({ default_view_mode: "compact" }, false)
          }
          Button {
            text: "Расширенный"
            selected: root.service && root.service.settings && root.service.settings.default_view_mode === "expanded"
            bordered: true
            fontSize: Style.font.caption
            foreground: root.fg
            accent: root.accent
            onClicked: if (root.service) root.service.updateSettings({ default_view_mode: "expanded" }, false)
          }
        }
      }

      Row {
        spacing: Style.space(8)
        Button {
          text: "Сохранить параметры"
          selected: true
          bordered: true
          foreground: root.fg
          accent: root.accent
          onClicked: {
            if (!root.service) return
            var mins = Math.max(1, parseInt(intervalInput.text, 10) || 15)
            var th = [
              Math.max(1, parseInt(t1Input.text, 10) || 1),
              Math.max(2, parseInt(t2Input.text, 10) || 2),
              Math.max(3, parseInt(t3Input.text, 10) || 4),
              Math.max(4, parseInt(t4Input.text, 10) || 6)
            ]
            root.service.updateSettings({
              refresh_interval_minutes: mins,
              heatmap_thresholds: th
            }, true)
          }
        }

        Button {
          text: "Очистить локальный кэш"
          bordered: true
          foreground: root.fg
          onClicked: if (root.service) root.service.clearCache()
        }

        Text {
          visible: root.statusNotice !== ""
          anchors.verticalCenter: parent.verticalCenter
          text: root.statusNotice
          textFormat: Text.PlainText
          font.family: Style.font.family
          font.pixelSize: Style.font.caption
          color: root.accent
        }
      }
    }

    // Metadata & Diagnostics
    StatCard {
      width: parent.width
      spacing: Style.space(4)

      Text {
        text: "ИНФОРМАЦИЯ О БАЗЕ И ЗАПУСКЕ"
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.caption
        font.bold: true
        color: root.dimFg
      }
      Text {
        text: "Первый запуск: " + (root.service && root.service.meta.first_run_at ? root.service.meta.first_run_at : "—")
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.bodySmall
        color: root.fg
      }
      Text {
        text: "Начало сбора достоверной истории: " + (root.service && root.service.meta.history_start_date ? root.service.meta.history_start_date : "—")
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.bodySmall
        color: root.fg
      }
      Text {
        text: "Последнее обновление: " + (root.service && root.service.updatedAtIso ? root.service.updatedAtIso : "—")
        textFormat: Text.PlainText
        font.family: Style.font.family
        font.pixelSize: Style.font.bodySmall
        color: root.dimFg
      }
    }
  }
}
