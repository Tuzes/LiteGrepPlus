"""Small native GTK URI-list drag source for OS-to-WebView testing."""
import sys
from pathlib import Path
import gi
gi.require_version('Gtk','3.0')
from gi.repository import Gtk,Gdk
w=Gtk.Window(title='LiteGrep QA drag source');w.set_decorated(False)
w.set_default_size(180,80);w.move(1030,30)
button=Gtk.Button(label='Drag fixture files');w.add(button);w.show_all()
button.drag_source_set(Gdk.ModifierType.BUTTON1_MASK,[Gtk.TargetEntry.new('text/uri-list',0,0)],Gdk.DragAction.COPY)
button.connect('drag-data-get',lambda _,context,data,info,t:data.set_uris([Path(p).as_uri() for p in sys.argv[1:]]))
Gtk.main()
