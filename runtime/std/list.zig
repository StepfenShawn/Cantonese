//! Builtin `list` class for the Cantonese runtime.
//!
//! Lists are ordinary instances of this class; the backing array lives in a
//! `ListData` payload attached to the instance via `Instance.native`.

const std = @import("std");
const rt = @import("../runtime.zig");

pub const ListData = struct {
    len: usize,
    capacity: usize,
    items: []rt.Value,
};

var list_class: ?*rt.Class = null;

fn allocData(capacity: usize) *ListData {
    const data = rt.alloc(ListData);
    data.capacity = if (capacity < 4) 4 else capacity;
    data.len = 0;
    data.items = rt.allocSlice(rt.Value, data.capacity);
    return data;
}

fn dataOf(value: rt.Value) *ListData {
    const instance = switch (value) {
        .instance => |i| i,
        else => rt.panicMsg("value is not a list"),
    };
    if (instance.cls != ensureClass()) rt.panicMsg("value is not a list");
    const raw = instance.native orelse rt.panicMsg("list has no storage");
    const data: *ListData = @ptrCast(@alignCast(raw));
    return data;
}

pub fn isList(value: rt.Value) bool {
    return switch (value) {
        .instance => |instance| instance.cls == ensureClass(),
        else => false,
    };
}

pub fn ensureClass() *rt.Class {
    if (list_class) |cls| return cls;

    const class_value = rt.classNew("list", rt.nilValue());
    const cls = switch (class_value) {
        .class => |c| c,
        else => unreachable,
    };
    rt.classSetConstructor(class_value, constructor);
    rt.classAddMethod(class_value, "__len__", methodLen);
    rt.classAddMethod(class_value, "__getitem__", methodGetIndex);
    rt.classAddMethod(class_value, "__setitem__", methodSetIndex);
    rt.classAddMethod(class_value, "__repr__", methodRepr);
    rt.classAddMethod(class_value, "__eq__", methodEq);
    rt.classAddMethod(class_value, "__add__", methodAdd);
    rt.classAddMethod(class_value, "append", methodAppend);

    list_class = cls;
    rt.list_class = cls;
    return cls;
}

pub fn install() rt.Value {
    return .{ .class = ensureClass() };
}

pub fn fromValues(items: []const rt.Value) rt.Value {
    const cls = ensureClass();
    const instance = rt.allocInstance(cls);
    const data = allocData(items.len);
    data.len = items.len;
    @memcpy(data.items[0..items.len], items);
    instance.native = @ptrCast(data);
    return .{ .instance = instance };
}

pub fn asData(value: rt.Value) *ListData {
    return dataOf(value);
}

fn constructor(instance: *rt.Instance, args: []const rt.Value) void {
    if (args.len == 0) {
        const data = allocData(0);
        instance.native = @ptrCast(data);
        return;
    }
    if (args.len == 1 and isList(args[0])) {
        const source = dataOf(args[0]);
        const data = allocData(source.len);
        data.len = source.len;
        @memcpy(data.items[0..source.len], source.items[0..source.len]);
        instance.native = @ptrCast(data);
        return;
    }
    rt.panicMsg("list() expects zero arguments or another list");
}

fn methodLen(args: rt.Args) rt.Value {
    const argv = args.positional;
    return rt.integer(@intCast(dataOf(argv[0]).len));
}

fn methodGetIndex(args: rt.Args) rt.Value {
    const argv = args.positional;
    if (argv.len < 2) rt.panicMsg("list index expects an index");
    const data = dataOf(argv[0]);
    return data.items[rt.indexToInt(argv[1], data.len)];
}

fn methodSetIndex(args: rt.Args) rt.Value {
    const argv = args.positional;
    if (argv.len < 3) rt.panicMsg("list index assignment expects an index and a value");
    const data = dataOf(argv[0]);
    data.items[rt.indexToInt(argv[1], data.len)] = argv[2];
    return rt.nilValue();
}

fn methodRepr(args: rt.Args) rt.Value {
    const argv = args.positional;
    const data = dataOf(argv[0]);
    var allocating: std.Io.Writer.Allocating = .init(rt.allocator);
    const writer = &allocating.writer;
    writer.writeByte('[') catch {};
    var i: usize = 0;
    while (i < data.len) : (i += 1) {
        if (i > 0) writer.writeAll(", ") catch {};
        rt.writeValue(writer, data.items[i]);
    }
    writer.writeByte(']') catch {};
    return rt.string(allocating.written());
}

fn methodEq(args: rt.Args) rt.Value {
    const argv = args.positional;
    if (argv.len < 2) return rt.boolean(false);
    const other = argv[1];
    if (!isList(other)) return rt.boolean(false);
    const left = dataOf(argv[0]);
    const right = dataOf(other);
    if (left.len != right.len) return rt.boolean(false);
    var i: usize = 0;
    while (i < left.len) : (i += 1) {
        if (!rt.equal(left.items[i], right.items[i])) return rt.boolean(false);
    }
    return rt.boolean(true);
}

fn methodAdd(args: rt.Args) rt.Value {
    const argv = args.positional;
    if (argv.len < 2) rt.panicMsg("list concatenation expects another list");
    const other = argv[1];
    if (!isList(other)) rt.panicMsg("can only concatenate list to list");
    const left = dataOf(argv[0]);
    const right = dataOf(other);
    const cls = ensureClass();
    const instance = rt.allocInstance(cls);
    const data = allocData(left.len + right.len);
    data.len = left.len + right.len;
    @memcpy(data.items[0..left.len], left.items[0..left.len]);
    @memcpy(data.items[left.len..][0..right.len], right.items[0..right.len]);
    instance.native = @ptrCast(data);
    return .{ .instance = instance };
}

fn methodAppend(args: rt.Args) rt.Value {
    const argv = args.positional;
    if (argv.len < 2) rt.panicMsg("append expects a value");
    const data = dataOf(argv[0]);
    if (data.len == data.capacity) {
        data.capacity = if (data.capacity == 0) 4 else data.capacity * 2;
        data.items = rt.reallocSlice(rt.Value, data.items, data.capacity);
    }
    data.items[data.len] = argv[1];
    data.len += 1;
    return rt.nilValue();
}
