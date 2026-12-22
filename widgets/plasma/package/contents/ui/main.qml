// Device Center batteries for KDE Plasma 6. It runs one program at a time, `dcx widget`, which
// waits for the next change and ends; there is no polling. Every text is plain text: a device's
// name comes from the device.
pragma ComponentBehavior: Bound

import QtQuick
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import org.kde.plasma.components as PlasmaComponents
import org.kde.plasma.plasma5support as Plasma5Support
import org.kde.plasma.plasmoid
import "model.js" as Model

PlasmoidItem {
    id: root

    property var shown: Model.starting()
    property string rev: "0"
    property string waitingFor: ""
    property double startedAt: 0
    property int delay: 0

    function start() {
        next.stop();
        if (waitingFor !== "")
            programs.disconnectSource(waitingFor);
        waitingFor = Model.command(rev);
        startedAt = Date.now();
        programs.connectSource(waitingFor);
    }

    function severityColor(severity) {
        return severity === "critical" ? Kirigami.Theme.negativeTextColor
            : severity === "low" ? Kirigami.Theme.neutralTextColor : Kirigami.Theme.textColor;
    }

    toolTipMainText: "Batteries"
    toolTipTextFormat: Text.PlainText
    toolTipSubText: shown.devices.length === 0 ? shown.message
        : shown.devices.slice(0, 8).map(d => d.name + ": " + d.line + (d.noise ? " · " + d.noise : "")).concat(shown.note || []).join("\n")

    Component.onCompleted: start()

    Plasma5Support.DataSource {
        id: programs
        engine: "executable"
        connectedSources: []
        onNewData: (source, data) => {
            // Disconnecting ends the source, so the same command can run again later.
            disconnectSource(source);
            if (source !== root.waitingFor)
                return;
            root.waitingFor = "";
            const result = Model.result(data["exit code"], data["stdout"], data["stderr"]);
            root.shown = result.view;
            root.rev = result.rev;
            root.delay = Model.nextDelay(result.ok, Date.now() - root.startedAt, root.delay);
            next.interval = root.delay;
            next.start();
        }
    }

    Timer {
        id: next
        repeat: false
        onTriggered: root.start()
    }

    compactRepresentation: MouseArea {
        Layout.minimumWidth: row.implicitWidth
        onClicked: root.expanded = !root.expanded

        RowLayout {
            id: row
            anchors.centerIn: parent
            spacing: Kirigami.Units.smallSpacing

            Kirigami.Icon {
                source: root.shown.icon
                Layout.preferredWidth: Kirigami.Units.iconSizes.small
                Layout.preferredHeight: Kirigami.Units.iconSizes.small
                opacity: root.shown.state === "ok" ? 1 : 0.5
            }
            PlasmaComponents.Label {
                text: root.shown.summary
                textFormat: Text.PlainText
                color: root.severityColor(root.shown.severity)
                visible: text !== ""
            }
        }
    }

    fullRepresentation: ColumnLayout {
        Layout.minimumWidth: Kirigami.Units.gridUnit * 18
        Layout.maximumWidth: Kirigami.Units.gridUnit * 24
        Layout.minimumHeight: Kirigami.Units.gridUnit * 10
        Layout.preferredHeight: Math.min(list.contentHeight + Kirigami.Units.gridUnit * 3, Kirigami.Units.gridUnit * 24)
        spacing: Kirigami.Units.smallSpacing

        PlasmaComponents.Label {
            Layout.fillWidth: true
            Layout.margins: Kirigami.Units.smallSpacing
            visible: text !== ""
            text: root.shown.message || root.shown.note
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
        }
        PlasmaComponents.Button {
            Layout.alignment: Qt.AlignHCenter
            visible: ["missing", "old", "unavailable"].includes(root.shown.state)
            text: "Try again"
            onClicked: {
                root.delay = 0;
                root.start();
            }
        }
        ListView {
            id: list
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: Kirigami.Units.largeSpacing
            model: root.shown.devices

            delegate: ColumnLayout {
                id: entry
                required property var modelData
                width: ListView.view.width
                spacing: 0

                PlasmaComponents.Label {
                    Layout.fillWidth: true
                    text: entry.modelData.name
                    textFormat: Text.PlainText
                    elide: Text.ElideRight
                    font.bold: true
                }
                PlasmaComponents.Label {
                    Layout.fillWidth: true
                    text: entry.modelData.line
                    textFormat: Text.PlainText
                    wrapMode: Text.Wrap
                    color: root.severityColor(entry.modelData.severity)
                    opacity: entry.modelData.lowest ? 1 : 0.6
                }
                PlasmaComponents.Label {
                    Layout.fillWidth: true
                    visible: entry.modelData.noise !== ""
                    text: entry.modelData.noise
                    textFormat: Text.PlainText
                    opacity: 0.7
                }
            }
        }
    }
}
