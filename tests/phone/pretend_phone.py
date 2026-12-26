"""A pretend phone for the test of system/src/phone: it answers in place of BlueZ, obexd and the
telephony part of PipeWire, so contacts, messages, files and calls are tried without a radio."""

import os
import sys

import dbus
import dbus.service
from dbus.mainloop.glib import DBusGMainLoop
from gi.repository import GLib

ADDRESS = "AA:BB:CC:00:11:22"
PROPERTIES = "org.freedesktop.DBus.Properties"
MANAGER = "org.freedesktop.DBus.ObjectManager"
BASE = "-0000-1000-8000-00805f9b34fb"
ADAPTER = "/org/bluez/hci0"
DEVICE = ADAPTER + "/dev_" + ADDRESS.replace(":", "_")
OBEX = "org.bluez.obex"
PHONE = "org.pipewire.Telephony"
TOP = "/org/pipewire/Telephony"

BOOK = """BEGIN:VCARD\r\nVERSION:3.0\r\nFN:Ada Brook\r\nN:Brook;Ada\r\nTEL;TYPE=CELL:+491715550101\r\nEND:VCARD\r\n"""
CALLS = """BEGIN:VCARD\r\nVERSION:3.0\r\nFN:\r\nN:\r\nTEL:+491715550101\r\nX-IRMC-CALL-DATETIME;TYPE=MISSED:20261224T101500\r\nEND:VCARD\r\n"""

DBusGMainLoop(set_as_default=True)
system, session = dbus.SystemBus(), dbus.SessionBus()
said = []


def variants(values):
    return dbus.Dictionary(values, signature="sv")


class Thing(dbus.service.Object):
    """An object with properties, and with others below it."""

    def __init__(self, bus, path, interfaces, below=None):
        super().__init__(bus, path)
        self.interfaces, self.below = interfaces, below if below is not None else {}

    @dbus.service.method(PROPERTIES, in_signature="ss", out_signature="v")
    def Get(self, interface, name):
        return self.interfaces[interface][name]

    @dbus.service.method(PROPERTIES, in_signature="s", out_signature="a{sv}")
    def GetAll(self, interface):
        return variants(self.interfaces[interface])

    @dbus.service.method(PROPERTIES, in_signature="ssv")
    def Set(self, interface, name, value):
        self.change(interface, **{name: value})

    @dbus.service.signal(PROPERTIES, signature="sa{sv}as")
    def PropertiesChanged(self, interface, changed, gone):
        pass

    def change(self, interface, **values):
        self.interfaces[interface].update(values)
        self.PropertiesChanged(interface, variants(values), dbus.Array([], signature="s"))

    @dbus.service.method(MANAGER, out_signature="a{oa{sa{sv}}}")
    def GetManagedObjects(self):
        found = {path: {name: variants(values) for name, values in thing.interfaces.items()} for path, thing in self.below.items()}
        return dbus.Dictionary(found, signature="oa{sa{sv}}")

    @dbus.service.signal(MANAGER, signature="oa{sa{sv}}")
    def InterfacesAdded(self, path, interfaces):
        pass

    @dbus.service.signal(MANAGER, signature="oas")
    def InterfacesRemoved(self, path, interfaces):
        pass

    def add(self, path, thing):
        self.below[path] = thing
        self.InterfacesAdded(path, {name: variants(values) for name, values in thing.interfaces.items()})

    def drop(self, path):
        thing = self.below.pop(path)
        self.InterfacesRemoved(path, list(thing.interfaces))
        thing.remove_from_connection()


# ---------- BlueZ ----------


class Radio(Thing):
    @dbus.service.method("org.bluez.Adapter1")
    def StartDiscovery(self):
        said.append("search")
        if DEVICE not in bluez.below:
            bluez.add(DEVICE, phone)

    @dbus.service.method("org.bluez.Adapter1")
    def StopDiscovery(self):
        said.append("end of search")

    @dbus.service.method("org.bluez.Adapter1", in_signature="o")
    def RemoveDevice(self, path):
        said.append("removed")
        bluez.drop(path)


class Agents(dbus.service.Object):
    agent = None

    @dbus.service.method("org.bluez.AgentManager1", in_signature="os", sender_keyword="sender")
    def RegisterAgent(self, path, _, sender=None):
        Agents.agent = dbus.Interface(system.get_object(sender, path, introspect=False), "org.bluez.Agent1")

    @dbus.service.method("org.bluez.AgentManager1", in_signature="o")
    def RequestDefaultAgent(self, _):
        pass

    @dbus.service.method("org.bluez.AgentManager1", in_signature="o")
    def UnregisterAgent(self, _):
        pass


class Phone(Thing):
    @dbus.service.method("org.bluez.Device1", async_callbacks=("done", "failed"))
    def Pair(self, done, failed):
        def yes():
            self.change("org.bluez.Device1", Paired=True)
            done()

        def no(_):
            failed(dbus.DBusException("Authentication Rejected", name="org.bluez.Error.AuthenticationRejected"))

        Agents.agent.RequestConfirmation(dbus.ObjectPath(DEVICE), dbus.UInt32(4711), reply_handler=yes, error_handler=no)

    @dbus.service.method("org.bluez.Device1")
    def Connect(self):
        self.change("org.bluez.Device1", Connected=True)


class Accessory(Thing):
    """A keyboard on which a code is typed, an old one with the code 0000, and one on which nobody types."""

    waiting = None

    def ends(self, done, failed, right, name="AuthenticationFailed"):
        done() if right else failed(dbus.DBusException("Authentication Failed", name=f"org.bluez.Error.{name}"))

    @dbus.service.method("org.bluez.Device1", async_callbacks=("done", "failed"))
    def Pair(self, done, failed):
        path, way = dbus.ObjectPath(self.__dbus_object_path__), self.__dbus_object_path__[-2:]
        agent, nothing = Agents.agent, {"reply_handler": lambda *_: None, "error_handler": print}
        if way == "33":
            agent.DisplayPasskey(path, dbus.UInt32(4711), dbus.UInt16(0), **nothing)
            GLib.timeout_add(150, lambda: agent.DisplayPasskey(path, dbus.UInt32(4711), dbus.UInt16(6), **nothing))
            GLib.timeout_add(400, lambda: self.ends(done, failed, True))
        elif way == "44":
            agent.RequestPinCode(
                path, reply_handler=lambda code: self.ends(done, failed, code == "0000"),
                error_handler=lambda _: self.ends(done, failed, False, "AuthenticationRejected"),
            )
        else:
            agent.DisplayPinCode(path, "123456", **nothing)
            self.waiting = lambda: self.ends(done, failed, False, "AuthenticationCanceled")

    @dbus.service.method("org.bluez.Device1")
    def CancelPairing(self):
        self.waiting()


services = [number + BASE for number in ("00001105", "0000111f", "0000112f", "00001132")]
phone = Phone(system, DEVICE, {
    "org.bluez.Device1": {
        "Address": ADDRESS, "Alias": "Test Phone", "Class": dbus.UInt32(0x5A020C), "Paired": False, "Connected": False, "Trusted": False,
        "UUIDs": dbus.Array(services, signature="s"),
    },
    "org.bluez.Battery1": {"Percentage": dbus.Byte(64)},
})
radio = Radio(system, ADAPTER, {"org.bluez.Adapter1": {"Powered": True, "Discoverable": False, "DiscoverableTimeout": dbus.UInt32(0)}})
accessories = {
    f"{ADAPTER}/dev_AA_BB_CC_00_11_{end}": {"org.bluez.Device1": {"Address": f"AA:BB:CC:00:11:{end}", "Alias": f"Keyboard {end}", "Paired": False, "Connected": False}}
    for end in ("33", "44", "55")
}
bluez = Thing(system, "/", {}, {ADAPTER: radio, **{path: Accessory(system, path, about) for path, about in accessories.items()}})
agents = Agents(system, "/org/bluez")


# ---------- obexd ----------

last = 0


def transfer(then=None, **about):
    """Something on its way. It arrives a moment later."""
    global last
    last += 1
    path = f"/org/bluez/obex/client/session1/transfer{last}"
    thing = Thing(session, path, {OBEX + ".Transfer1": {"Status": "queued", "Session": dbus.ObjectPath(SESSION), **about}})

    def end():
        if then:
            then()
        thing.change(OBEX + ".Transfer1", Status="complete", Transferred=dbus.UInt64(10))

    if then is not None:
        GLib.timeout_add(150, end)
    return dbus.ObjectPath(path), variants(thing.interfaces[OBEX + ".Transfer1"]), end


def write(path, text):
    with open(path, "w", encoding="utf-8") as file:
        file.write(text)


SESSION = "/org/bluez/obex/client/session1"


class Obex(dbus.service.Object):
    agent = None

    @dbus.service.method(OBEX + ".Client1", in_signature="sa{sv}", out_signature="o")
    def CreateSession(self, address, about):
        said.append(f"session {about['Target']}")
        return dbus.ObjectPath(SESSION)

    @dbus.service.method(OBEX + ".Client1", in_signature="o")
    def RemoveSession(self, _):
        pass

    @dbus.service.method(OBEX + ".AgentManager1", in_signature="o", sender_keyword="sender")
    def RegisterAgent(self, path, sender=None):
        Obex.agent = dbus.Interface(session.get_object(sender, path, introspect=False), OBEX + ".Agent1")


class Text(Thing):
    words = "Are you home?"

    @dbus.service.method(OBEX + ".Message1", in_signature="sb", out_signature="oa{sv}")
    def Get(self, place, _):  # noqa: F811, the other one belongs to the properties
        card = "BEGIN:VCARD\r\nVERSION:2.1\r\nN:\r\nTEL:+491715550101\r\nEND:VCARD\r\n"
        body = f"BEGIN:BMSG\r\nVERSION:1.0\r\n{card}BEGIN:BENV\r\nBEGIN:BBODY\r\nBEGIN:MSG\r\n{self.words}\r\nEND:MSG\r\nEND:BBODY\r\nEND:BENV\r\nEND:BMSG\r\n"
        return transfer(lambda: write(place, body))[:2]


class Session(Thing):
    texts = {}

    @dbus.service.method(OBEX + ".ObjectPush1", in_signature="s", out_signature="oa{sv}")
    def SendFile(self, path):
        with open(path, "rb") as file:
            said.append(f"file {os.path.basename(path)} {len(file.read())}")
        return transfer(lambda: None)[:2]

    @dbus.service.method(OBEX + ".PhonebookAccess1", in_signature="ss")
    def Select(self, _, book):
        self.book = book

    @dbus.service.method(OBEX + ".PhonebookAccess1", in_signature="sa{sv}", out_signature="oa{sv}")
    def PullAll(self, place, _):
        text = BOOK if self.book == "pb" else CALLS
        return transfer(lambda: write(place, text))[:2]

    @dbus.service.method(OBEX + ".MessageAccess1", in_signature="s")
    def SetFolder(self, _):
        pass

    @dbus.service.method(OBEX + ".MessageAccess1", in_signature="sa{sv}", out_signature="a{oa{sv}}")
    def ListMessages(self, folder, _):
        found = {path: variants(about) for path, about in self.texts.items() if about["Folder"] == folder}
        return dbus.Dictionary(found, signature="oa{sv}")

    @dbus.service.method(OBEX + ".MessageAccess1", in_signature="ssa{sv}", out_signature="oa{sv}")
    def PushMessage(self, path, folder, _):
        with open(path, encoding="utf-8", newline="") as file:
            text = file.read()
        number = text.split("BEGIN:BENV")[1].split("TEL:")[1].split("\r\n")[0]
        said.append(f"text {folder} {number}: " + text.split("BEGIN:MSG\r\n")[1].split("\r\nEND:MSG")[0])
        return transfer(lambda: None)[:2]


def text(number, words, folder="inbox"):
    who = {"SenderAddress": "+491715550101"} if folder == "inbox" else {"RecipientAddress": "+491715550101"}
    Session.texts[f"{SESSION}/message{number}"] = {"Folder": folder, "Subject": words, "Timestamp": f"20261224T1015{number:02}", "Type": "SMS_GSM", "Read": False, **who}


text(1, "Hello there")
text(2, "Hi Ada", "sent")
obex = Obex(session, "/org/bluez/obex")
obex_top = Thing(session, "/", {})
opened = Session(session, SESSION, {OBEX + ".Session1": {"Destination": ADDRESS}})


# ---------- Calls ----------


class Call(Thing):
    @dbus.service.method(PHONE + ".Call1")
    def Answer(self):
        said.append("answered")
        self.change(PHONE + ".Call1", State="active")

    @dbus.service.method(PHONE + ".Call1")
    def Hangup(self):
        said.append("hung up")
        gateway.drop(TOP + "/ag1/call1")


class Gateway(Thing):
    @dbus.service.method(PHONE + ".AudioGateway1", in_signature="s")
    def Dial(self, number):
        said.append(f"dialled {number}")
        begin("dialing", number)

    @dbus.service.method(PHONE + ".AudioGateway1", in_signature="s")
    def SendTones(self, tones):
        said.append(f"tones {tones}")


def begin(state, number):
    path = TOP + "/ag1/call1"
    gateway.add(path, Call(session, path, {PHONE + ".Call1": {"LineIdentification": number, "Name": "", "State": state, "Multiparty": False}}))


gateway = Gateway(session, TOP + "/ag1", {PHONE + ".AudioGateway1": {"Address": ADDRESS}})
telephony = Thing(session, TOP, {}, {TOP + "/ag1": gateway})


# ---------- What the test asks for ----------


class Hand(dbus.service.Object):
    @dbus.service.method("test.Phone", in_signature="s", out_signature="as")
    def Do(self, what):
        if what == "ring":
            begin("incoming", "+491715550101")
        elif what == "write":
            text(3, "Are you home?")
            path = f"{SESSION}/message3"
            obex_top.add(path, Text(session, path, {OBEX + ".Message1": {"Folder": "inbox"}}))
        elif what == "send":
            path, _, end = transfer(Name="Beach.jpg", Size=dbus.UInt64(10))

            def yes(place):
                write(place, "0123456789")
                GLib.timeout_add(200, end)

            Obex.agent.AuthorizePush(path, reply_handler=yes, error_handler=lambda error: said.append(f"refused {error.get_dbus_name()}"))
        return dbus.Array(said, signature="s")


hand = Hand(session, "/test")
names = [dbus.service.BusName(name, bus) for bus, name in ((system, "org.bluez"), (session, OBEX), (session, PHONE), (session, "test.Phone"))]
print("ready", flush=True)
try:
    GLib.MainLoop().run()
except KeyboardInterrupt:
    sys.exit()
