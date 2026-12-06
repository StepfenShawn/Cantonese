//! Builtin `map` class for the Cantonese runtime.
//!
//! Maps are ordinary instances of this class; the backing storage lives in a
//! `MapData` payload attached to the instance via `Instance.native`.

const std = @import("std");
const rt = @import("../runtime.zig");

pub const MapData = struct {
    len: usize,
    capacity: usize,
    keys: []rt.Value,
    values: []rt.Value,
};

var map_class: ?*rt.Class = null;

fn allocData(capacity: usize) *MapData {
    const data = rt.alloc(MapData);
    data.capacity = if (capacity < 4) 4 else capacity;
    data.len = 0;
    data.keys = rt.allocSlice(rt.Value, data.capacity);
    data.values = rt.allocSlice(rt.Value, data.capacity);
    return data;
}

fn dataOf(value: rt.Value) *MapData {
    const instance = switch (value) {
        .instance => |i| i,
        else => rt.panicMsg("value is not a map"),
    };
    if (instance.cls != ensureClass()) rt.panicMsg("value is not a map");
    const raw = instance.native orelse rt.panicMsg("map has no storage");
    const data: *MapData = @ptrCast(@alignCast(raw));
    return data;
}

pub fn isMap(value: rt.Value) bool {
    return switch (value) {
        .instance => |instance| instance.cls == ensureClass(),
        else => false,
    };
}

pub fn ensureClass() *rt.Class {
    if (map_class) |cls| return cls;

    const class_value = rt.classNew("map", rt.nilValue());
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

    map_class = cls;
    rt.map_class = cls;
    return cls;
}

pub fn install() rt.Value {
    return .{ .class = ensureClass() };
}

fn setEntry(data: *MapData, key: rt.Value, value: rt.Value) void {
    var i: usize = 0;
    while (i < data.len) : (i += 1) {
        if (rt.equal(data.keys[i], key)) {
            data.values[i] = value;
            return;
        }
    }
    if (data.len == data.capacity) {
        data.capacity *= 2;
        data.keys = rt.reallocSlice(rt.Value, data.keys, data.capacity);
        data.values = rt.reallocSlice(rt.Value, data.values, data.capacity);
    }
    data.keys[data.len] = key;
    data.values[data.len] = value;
    data.len += 1;
}

fn getEntry(data: *MapData, key: rt.Value) ?rt.Value {
    var i: usize = 0;
    while (i < data.len) : (i += 1) {
        if (rt.equal(data.keys[i], key)) return data.values[i];
    }
    return null;
}

pub fn fromValues(keys: []const rt.Value, values: []const rt.Value) rt.Value {
    const cls = ensureClass();
    const instance = rt.allocInstance(cls);
    const data = allocData(keys.len);
    var i: usize = 0;
    while (i < keys.len and i < values.len) : (i += 1) {
        setEntry(data, keys[i], values[i]);
    }
    instance.native = @ptrCast(data);
    return .{ .instance = instance };
}

pub fn asData(value: rt.Value) *MapData {
    return dataOf(value);
}

fn constructor(instance: *rt.Instance, args: []const rt.Value) void {
    if (args.len != 0) rt.panicMsg("map() does not accept arguments");
    const data = allocData(0);
    instance.native = @ptrCast(data);
}

fn methodLen(args: rt.Args) rt.Value {
    const argv = args.positional;
    return rt.integer(@intCast(dataOf(argv[0]).len));
}

fn methodGetIndex(args: rt.Args) rt.Value {
    const argv = args.positional;
    if (argv.len < 2) rt.panicMsg("map index expects a key");
    const data = dataOf(argv[0]);
    return getEntry(data, argv[1]) orelse rt.panicMsg("key not found");
}

fn methodSetIndex(args: rt.Args) rt.Value {
    const argv = args.positional;
    if (argv.len < 3) rt.panicMsg("map index assignment expects a key and a value");
    setEntry(dataOf(argv[0]), argv[1], argv[2]);
    return rt.nilValue();
}

fn methodRepr(args: rt.Args) rt.Value {
    const argv = args.positional;
    const data = dataOf(argv[0]);
    var allocating: std.Io.Writer.Allocating = .init(rt.allocator);
    const writer = &allocating.writer;
    writer.writeByte('{') catch {};
    var i: usize = 0;
    while (i < data.len) : (i += 1) {
        if (i > 0) writer.writeAll(", ") catch {};
        rt.writeValue(writer, data.keys[i]);
        writer.writeAll(": ") catch {};
        rt.writeValue(writer, data.values[i]);
    }
    writer.writeByte('}') catch {};
    return rt.string(allocating.written());
}

fn methodEq(args: rt.Args) rt.Value {
    const argv = args.positional;
    if (argv.len < 2) return rt.boolean(false);
    const other = argv[1];
    if (!isMap(other)) return rt.boolean(false);
    const left = dataOf(argv[0]);
    const right = dataOf(other);
    if (left.len != right.len) return rt.boolean(false);
    var i: usize = 0;
    while (i < left.len) : (i += 1) {
        const value = getEntry(right, left.keys[i]) orelse return rt.boolean(false);
        if (!rt.equal(left.values[i], value)) return rt.boolean(false);
    }
    return rt.boolean(true);
}
