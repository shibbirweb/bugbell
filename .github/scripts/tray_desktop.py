"""Stands in for the part of a Linux desktop that shows tray icons, for smoke-linux.sh.

host <file>            takes the icons and writes the bus name of the last one to the file
click <file> <label>   chooses the menu item whose text starts with the label
"""

import sys

import dbus
import dbus.mainloop.glib
import dbus.service
from gi.repository import GLib

WATCHER = "org.kde.StatusNotifierWatcher"
MENU = "com.canonical.dbusmenu"


class Watcher(dbus.service.Object):
    def __init__(self, bus, icon_file):
        super().__init__(bus, "/StatusNotifierWatcher")
        self.icon_file = icon_file

    @dbus.service.method(WATCHER, in_signature="s", sender_keyword="sender")
    def RegisterStatusNotifierItem(self, service, sender=None):
        with open(self.icon_file, "w", encoding="utf-8") as icon_file:
            icon_file.write(sender)

    @dbus.service.method(dbus.PROPERTIES_IFACE, in_signature="ss", out_signature="v")
    def Get(self, interface, name):
        return self.GetAll(interface)[name]

    @dbus.service.method(dbus.PROPERTIES_IFACE, in_signature="s", out_signature="a{sv}")
    def GetAll(self, interface):
        return {"IsStatusNotifierHostRegistered": True, "ProtocolVersion": 0}


def host(icon_file):
    dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
    bus = dbus.SessionBus()
    watcher_name = dbus.service.BusName(WATCHER, bus)
    watcher = Watcher(bus, icon_file)
    print("tray host runs:", watcher_name.get_name(), watcher, flush=True)
    GLib.MainLoop().run()


def click(icon_file, label):
    with open(icon_file, encoding="utf-8") as opened_file:
        bus_name = opened_file.read()
    bus = dbus.SessionBus()
    icon = dbus.Interface(bus.get_object(bus_name, "/StatusNotifierItem"), dbus.PROPERTIES_IFACE)
    properties = icon.GetAll("org.kde.StatusNotifierItem")
    menu = dbus.Interface(bus.get_object(bus_name, properties["Menu"]), MENU)
    _, (_, _, items) = menu.GetLayout(0, -1, dbus.Array([], signature="s"))
    labels = {int(item[0]): str(item[1].get("label", "")) for item in items}
    print("tooltip:", str(properties["ToolTip"][3]), "menu:", list(labels.values()), flush=True)
    item_id = next(item_id for item_id, text in labels.items() if text.startswith(label))
    menu.Event(item_id, "clicked", dbus.String("", variant_level=1), dbus.UInt32(0))


if sys.argv[1] == "host":
    host(sys.argv[2])
else:
    click(sys.argv[2], sys.argv[3])
