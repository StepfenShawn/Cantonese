//! Cantonese runtime written in Zig.
//!
//! The generated program imports this file and uses `Value` for every
//! Cantonese value.  Memory is intentionally never reclaimed: a Cantonese
//! program is a short-lived executable, so leaking values is acceptable and
//! keeps the generated code simple.

const std = @import("std");

pub const allocator = std.heap.page_allocator;

fn alloc(comptime T: type) *T {
    return allocator.create(T) catch oom();
}

fn allocSlice(comptime T: type, n: usize) []T {
    const len = if (n == 0) 1 else n;
    return allocator.alloc(T, len) catch oom();
}

fn reallocSlice(comptime T: type, old: []T, n: usize) []T {
    const len = if (n == 0) 1 else n;
    return allocator.realloc(old, len) catch oom();
}

fn oom() noreturn {
    std.debug.print("RUNTIME: out of memory\n", .{});
    std.process.exit(70);
}

pub const Tag = enum {
    nil,
    boolean,
    integer,
    float,
    string,
    list,
    map,
    function,
    class,
    instance,
};

pub const String = struct {
    data: []const u8,
};

pub const List = struct {
    len: usize,
    capacity: usize,
    items: []Value,
};

pub const Map = struct {
    len: usize,
    capacity: usize,
    keys: []Value,
    values: []Value,
};

pub const NativeFn = *const fn (i32, []const Value) Value;

pub const Function = struct {
    name: []const u8,
    native: NativeFn,
};

pub const Method = struct {
    name: []const u8,
    native: NativeFn,
};

pub const Class = struct {
    name: []const u8,
    parent: ?*Class,
    attr_count: usize,
    attr_capacity: usize,
    attr_names: [][]const u8,
    attr_defaults: []Value,
    method_count: usize,
    method_capacity: usize,
    methods: []Method,
};

pub const Instance = struct {
    cls: *Class,
    fields: *Map,
};

pub const Value = union(Tag) {
    nil: void,
    boolean: bool,
    integer: i64,
    float: f64,
    string: *String,
    list: *List,
    map: *Map,
    function: *Function,
    class: *Class,
    instance: *Instance,
};

/// Marks a generated variable as used without changing its value.  This keeps
/// Zig's unused-variable checks happy for hoisted declarations and parameters.
pub inline fn keep(value: anytype) void {
    std.mem.doNotOptimizeAway(value);
}

pub fn nilValue() Value {
    return .{ .nil = {} };
}

pub fn boolean(value: bool) Value {
    return .{ .boolean = value };
}

pub fn integer(value: i64) Value {
    return .{ .integer = value };
}

pub fn floating(value: f64) Value {
    return .{ .float = value };
}

pub fn string(value: []const u8) Value {
    const str = alloc(String);
    str.data = value;
    return .{ .string = str };
}

pub fn listFrom(items: []const Value) Value {
    const list = alloc(List);
    list.len = items.len;
    list.capacity = if (items.len < 4) 4 else items.len;
    list.items = allocSlice(Value, list.capacity);
    @memcpy(list.items[0..items.len], items);
    return .{ .list = list };
}

pub fn mapFrom(keys: []const Value, values: []const Value) Value {
    const map = alloc(Map);
    map.len = keys.len;
    map.capacity = if (keys.len < 4) 4 else keys.len;
    map.keys = allocSlice(Value, map.capacity);
    map.values = allocSlice(Value, map.capacity);
    @memcpy(map.keys[0..keys.len], keys);
    @memcpy(map.values[0..keys.len], values);
    return .{ .map = map };
}

pub fn functionValue(name: []const u8, native: NativeFn) Value {
    const function = alloc(Function);
    function.* = .{ .name = name, .native = native };
    return .{ .function = function };
}

pub fn classNew(name: []const u8, parent: Value) Value {
    const klass = alloc(Class);
    const parent_class: ?*Class = switch (parent) {
        .class => |c| c,
        else => null,
    };
    klass.* = .{
        .name = name,
        .parent = parent_class,
        .attr_count = 0,
        .attr_capacity = 4,
        .attr_names = allocSlice([]const u8, 4),
        .attr_defaults = allocSlice(Value, 4),
        .method_count = 0,
        .method_capacity = 4,
        .methods = allocSlice(Method, 4),
    };
    return .{ .class = klass };
}

fn requireClass(value: Value) *Class {
    return switch (value) {
        .class => |c| c,
        else => panicMsg("value is not a class"),
    };
}

pub fn classAddAttr(cls: Value, name: []const u8, default_value: Value) void {
    const klass = requireClass(cls);
    if (klass.attr_count == klass.attr_capacity) {
        klass.attr_capacity *= 2;
        klass.attr_names = reallocSlice([]const u8, klass.attr_names, klass.attr_capacity);
        klass.attr_defaults = reallocSlice(Value, klass.attr_defaults, klass.attr_capacity);
    }
    klass.attr_names[klass.attr_count] = name;
    klass.attr_defaults[klass.attr_count] = default_value;
    klass.attr_count += 1;
}

pub fn classAddMethod(cls: Value, name: []const u8, native: NativeFn) void {
    const klass = requireClass(cls);
    if (klass.method_count == klass.method_capacity) {
        klass.method_capacity *= 2;
        klass.methods = reallocSlice(Method, klass.methods, klass.method_capacity);
    }
    klass.methods[klass.method_count] = .{ .name = name, .native = native };
    klass.method_count += 1;
}

fn listAppend(list: *List, value: Value) void {
    if (list.len == list.capacity) {
        list.capacity = if (list.capacity == 0) 4 else list.capacity * 2;
        list.items = reallocSlice(Value, list.items, list.capacity);
    }
    list.items[list.len] = value;
    list.len += 1;
}

fn newMap() *Map {
    const map = alloc(Map);
    map.* = .{
        .len = 0,
        .capacity = 4,
        .keys = allocSlice(Value, 4),
        .values = allocSlice(Value, 4),
    };
    return map;
}

fn mapSet(map: *Map, key: Value, value: Value) void {
    var i: usize = 0;
    while (i < map.len) : (i += 1) {
        if (equal(map.keys[i], key)) {
            map.values[i] = value;
            return;
        }
    }
    if (map.len == map.capacity) {
        map.capacity *= 2;
        map.keys = reallocSlice(Value, map.keys, map.capacity);
        map.values = reallocSlice(Value, map.values, map.capacity);
    }
    map.keys[map.len] = key;
    map.values[map.len] = value;
    map.len += 1;
}

fn mapGet(map: *Map, key: Value) ?Value {
    var i: usize = 0;
    while (i < map.len) : (i += 1) {
        if (equal(map.keys[i], key)) return map.values[i];
    }
    return null;
}

fn applyDefaults(klass: *Class, fields: *Map) void {
    if (klass.parent) |parent| applyDefaults(parent, fields);
    var i: usize = 0;
    while (i < klass.attr_count) : (i += 1) {
        mapSet(fields, string(klass.attr_names[i]), klass.attr_defaults[i]);
    }
}

pub fn classInstantiate(cls: Value, keys: []const []const u8, values: []const Value) Value {
    const klass = requireClass(cls);
    const instance = alloc(Instance);
    instance.cls = klass;
    instance.fields = newMap();
    applyDefaults(klass, instance.fields);

    const result: Value = .{ .instance = instance };
    var i: usize = 0;
    while (i < keys.len and i < values.len) : (i += 1) {
        setAttr(result, keys[i], values[i]);
    }
    return result;
}

fn findMethod(klass: *Class, name: []const u8) ?*Method {
    var current: ?*Class = klass;
    while (current) |cls| : (current = cls.parent) {
        var i: usize = 0;
        while (i < cls.method_count) : (i += 1) {
            if (std.mem.eql(u8, cls.methods[i].name, name)) return &cls.methods[i];
        }
    }
    return null;
}

pub fn callMethod(object: Value, name: []const u8, args: []const Value) Value {
    const instance = switch (object) {
        .instance => |i| i,
        else => panicMsg("value has no methods"),
    };
    const method = findMethod(instance.cls, name) orelse panicMsg("method not found");
    const argv = allocSlice(Value, args.len + 1);
    argv[0] = object;
    @memcpy(argv[1 .. args.len + 1], args);
    return method.native(@intCast(argv.len), argv);
}

pub fn typeName(value: Value) []const u8 {
    return switch (value) {
        .nil => "NoneType",
        .boolean => "bool",
        .integer => "int",
        .float => "float",
        .string => "str",
        .list => "list",
        .map => "dict",
        .function => "function",
        .class => "class",
        .instance => "instance",
    };
}

pub fn truthy(value: Value) bool {
    return switch (value) {
        .nil => false,
        .boolean => |b| b,
        .integer => |i| i != 0,
        .float => |f| f != 0.0,
        .string => |s| s.data.len != 0,
        .list => |l| l.len != 0,
        .map => |m| m.len != 0,
        else => true,
    };
}

fn isNumber(value: Value) bool {
    return switch (value) {
        .integer, .float => true,
        else => false,
    };
}

fn asDouble(value: Value) f64 {
    return switch (value) {
        .integer => |i| @floatFromInt(i),
        .float => |f| f,
        else => panicMsg("expected a number"),
    };
}

pub fn equal(a: Value, b: Value) bool {
    if (isNumber(a) and isNumber(b)) {
        if (a == .integer and b == .integer) return a.integer == b.integer;
        return asDouble(a) == asDouble(b);
    }
    if (std.meta.activeTag(a) != std.meta.activeTag(b)) return false;
    return switch (a) {
        .nil => true,
        .boolean => a.boolean == b.boolean,
        .integer => a.integer == b.integer,
        .float => a.float == b.float,
        .string => std.mem.eql(u8, a.string.data, b.string.data),
        .list => blk: {
            if (a.list.len != b.list.len) break :blk false;
            var i: usize = 0;
            while (i < a.list.len) : (i += 1) {
                if (!equal(a.list.items[i], b.list.items[i])) break :blk false;
            }
            break :blk true;
        },
        .map => blk: {
            if (a.map.len != b.map.len) break :blk false;
            var i: usize = 0;
            while (i < a.map.len) : (i += 1) {
                if (!equal(a.map.values[i], b.map.values[i])) break :blk false;
            }
            break :blk true;
        },
        else => pointerOf(a) == pointerOf(b),
    };
}

fn pointerOf(value: Value) usize {
    return switch (value) {
        .function => |p| @intFromPtr(p),
        .class => |p| @intFromPtr(p),
        .instance => |p| @intFromPtr(p),
        else => 0,
    };
}

pub fn compare(a: Value, b: Value) i32 {
    if (isNumber(a) and isNumber(b)) {
        const left = asDouble(a);
        const right = asDouble(b);
        return if (left > right) 1 else if (left < right) -1 else 0;
    }
    if (a == .string and b == .string) {
        return switch (std.mem.order(u8, a.string.data, b.string.data)) {
            .lt => -1,
            .eq => 0,
            .gt => 1,
        };
    }
    panicMsg("values are not comparable");
}

pub fn add(a: Value, b: Value) Value {
    if (a == .integer and b == .integer) return integer(a.integer +% b.integer);
    if (a == .string and b == .string) return concat(a, b);
    if (a == .list and b == .list) {
        const result = listFrom(a.list.items[0..a.list.len]);
        var i: usize = 0;
        while (i < b.list.len) : (i += 1) listAppend(result.list, b.list.items[i]);
        return result;
    }
    if (isNumber(a) and isNumber(b)) return floating(asDouble(a) + asDouble(b));
    panicMsg("unsupported operand types for +");
}

pub fn sub(a: Value, b: Value) Value {
    if (a == .integer and b == .integer) return integer(a.integer -% b.integer);
    if (isNumber(a) and isNumber(b)) return floating(asDouble(a) - asDouble(b));
    panicMsg("unsupported operand types for -");
}

pub fn mul(a: Value, b: Value) Value {
    if (a == .integer and b == .integer) return integer(a.integer *% b.integer);
    if (isNumber(a) and isNumber(b)) return floating(asDouble(a) * asDouble(b));
    panicMsg("unsupported operand types for *");
}

pub fn div(a: Value, b: Value) Value {
    if (isNumber(a) and isNumber(b)) {
        const divisor = asDouble(b);
        if (divisor == 0.0) panicMsg("division by zero");
        return floating(asDouble(a) / divisor);
    }
    panicMsg("unsupported operand types for /");
}

pub fn floorDiv(a: Value, b: Value) Value {
    if (a == .integer and b == .integer) {
        if (b.integer == 0) panicMsg("division by zero");
        const left = a.integer;
        const right = b.integer;
        var quotient = @divTrunc(left, right);
        if ((@rem(left, right) != 0) and ((left < 0) != (right < 0))) {
            quotient -= 1;
        }
        return integer(quotient);
    }
    if (isNumber(a) and isNumber(b)) {
        const divisor = asDouble(b);
        if (divisor == 0.0) panicMsg("division by zero");
        return floating(@floor(asDouble(a) / divisor));
    }
    panicMsg("unsupported operand types for //");
}

pub fn mod(a: Value, b: Value) Value {
    if (a == .integer and b == .integer) {
        if (b.integer == 0) panicMsg("division by zero");
        var result = @rem(a.integer, b.integer);
        if (result != 0 and ((result < 0) != (b.integer < 0))) {
            result += b.integer;
        }
        return integer(result);
    }
    if (isNumber(a) and isNumber(b)) {
        const divisor = asDouble(b);
        if (divisor == 0.0) panicMsg("division by zero");
        return floating(@rem(asDouble(a), divisor));
    }
    panicMsg("unsupported operand types for %");
}

pub fn pow(a: Value, b: Value) Value {
    if (isNumber(a) and isNumber(b)) {
        const result = std.math.pow(f64, asDouble(a), asDouble(b));
        if (a == .integer and b == .integer and b.integer >= 0) {
            return integer(@intFromFloat(result));
        }
        return floating(result);
    }
    panicMsg("unsupported operand types for **");
}

pub fn concat(a: Value, b: Value) Value {
    if (a == .string and b == .string) {
        const left = a.string.data;
        const right = b.string.data;
        const buffer = allocSlice(u8, left.len + right.len);
        @memcpy(buffer[0..left.len], left);
        @memcpy(buffer[left.len..], right);
        return string(buffer);
    }
    if (a == .list and b == .list) return add(a, b);
    panicMsg("unsupported operand types for <->");
}

pub fn eq(a: Value, b: Value) Value {
    return boolean(equal(a, b));
}

pub fn not(value: Value) Value {
    return boolean(!truthy(value));
}

pub fn neg(value: Value) Value {
    return switch (value) {
        .integer => |i| integer(0 -% i),
        .float => |f| floating(-f),
        else => panicMsg("unsupported operand type for unary -"),
    };
}

pub fn bitNot(value: Value) Value {
    return switch (value) {
        .integer => |i| integer(~i),
        else => panicMsg("unsupported operand type for ~"),
    };
}

pub fn andValue(a: Value, b: Value) Value {
    return if (truthy(a)) b else a;
}

pub fn orValue(a: Value, b: Value) Value {
    return if (truthy(a)) a else b;
}

pub fn lt(a: Value, b: Value) Value {
    return boolean(compare(a, b) < 0);
}

pub fn le(a: Value, b: Value) Value {
    return boolean(compare(a, b) <= 0);
}

pub fn gt(a: Value, b: Value) Value {
    return boolean(compare(a, b) > 0);
}

pub fn ge(a: Value, b: Value) Value {
    return boolean(compare(a, b) >= 0);
}

fn indexToInt(key: Value, length: usize) usize {
    if (key != .integer) panicMsg("sequence index must be an integer");
    var position = key.integer;
    if (position < 0) position += @intCast(length);
    if (position < 0 or position >= @as(i64, @intCast(length))) panicMsg("index out of range");
    return @intCast(position);
}

pub fn index(container: Value, key: Value) Value {
    switch (container) {
        .list => |list| return list.items[indexToInt(key, list.len)],
        .string => |str| {
            const i = indexToInt(key, str.data.len);
            return string(str.data[i .. i + 1]);
        },
        .map => |map| return mapGet(map, key) orelse panicMsg("key not found"),
        else => panicMsg("value is not subscriptable"),
    }
}

pub fn setIndex(container: Value, key: Value, value: Value) void {
    switch (container) {
        .list => |list| {
            list.items[indexToInt(key, list.len)] = value;
        },
        .map => |map| mapSet(map, key, value),
        else => panicMsg("value does not support item assignment"),
    }
}

pub fn attr(object: Value, name: []const u8) Value {
    return switch (object) {
        .instance => |instance| mapGet(instance.fields, string(name)) orelse panicMsg("attribute not found"),
        else => panicMsg("value has no attributes"),
    };
}

pub fn setAttr(object: Value, name: []const u8, value: Value) void {
    switch (object) {
        .instance => |instance| mapSet(instance.fields, string(name), value),
        else => panicMsg("value does not support attribute assignment"),
    }
}

pub fn expectList(value: Value) *List {
    return switch (value) {
        .list => |l| l,
        else => panicMsg("value is not iterable"),
    };
}

fn printValue(w: *std.Io.Writer, value: Value) void {
    printValueFallible(w, value) catch {};
}

fn printValueFallible(w: *std.Io.Writer, value: Value) !void {
    switch (value) {
        .nil => try w.writeAll("None"),
        .boolean => |b| try w.writeAll(if (b) "True" else "False"),
        .integer => |i| try w.print("{d}", .{i}),
        .float => |f| try w.print("{d}", .{f}),
        .string => |s| try w.writeAll(s.data),
        .list => |list| {
            try w.writeByte('[');
            var i: usize = 0;
            while (i < list.len) : (i += 1) {
                if (i > 0) try w.writeAll(", ");
                try printValueFallible(w, list.items[i]);
            }
            try w.writeByte(']');
        },
        .map => |map| {
            try w.writeByte('{');
            var i: usize = 0;
            while (i < map.len) : (i += 1) {
                if (i > 0) try w.writeAll(", ");
                try printValueFallible(w, map.keys[i]);
                try w.writeAll(": ");
                try printValueFallible(w, map.values[i]);
            }
            try w.writeByte('}');
        },
        .function => |f| try w.print("<function {s}>", .{f.name}),
        .class => |c| try w.print("<class {s}>", .{c.name}),
        .instance => |i| try w.print("<instance {s}>", .{i.cls.name}),
    }
}

pub fn printValues(values: []const Value) void {
    const io = std.Io.Threaded.global_single_threaded.io();
    var buffer: [4096]u8 = undefined;
    var file_writer = std.Io.File.stdout().writerStreaming(io, &buffer);
    const w = &file_writer.interface;
    var i: usize = 0;
    while (i < values.len) : (i += 1) {
        if (i > 0) w.writeByte(' ') catch {};
        printValue(w, values[i]);
    }
    w.writeByte('\n') catch {};
    file_writer.flush() catch {};
}

pub fn printValuePublic(value: Value) void {
    const io = std.Io.Threaded.global_single_threaded.io();
    var buffer: [4096]u8 = undefined;
    var file_writer = std.Io.File.stdout().writerStreaming(io, &buffer);
    printValue(&file_writer.interface, value);
    file_writer.flush() catch {};
}

pub fn exit(status: i32) noreturn {
    std.process.exit(@intCast(status & 0xff));
}

pub fn panicMsg(message: []const u8) noreturn {
    std.debug.print("Cantonese runtime error: {s}\n", .{message});
    std.process.exit(1);
}

pub const builtinkind = enum { builtin_func, builtin_class };

pub const builtin = struct { name: []const u8, kind: builtinkind, func: NativeFn };

pub const can_builtins = [_]builtin{};
pub var can_enviroment: ?*Map = null;

pub fn envInit() void {
    if (can_enviroment != null)
        return;
    const raw = alloc(Map);
    const env_ptr: *Map = @ptrCast(@alignCast(raw));
    can_enviroment = env_ptr;
    @memset(std.mem.asBytes(env_ptr), 0);

    const env = Value{ .map = env_ptr };
    for (can_builtins) |b| {
        const value = switch (b.kind) {
            .builtin_func => functionValue(b.name, b.func),
            .buildtin_class => classNew(b.name, null),
        };
        setIndex(env, string(b.name), value);
    }
}

pub fn envGet(name: []const u8) Value {
    if (can_enviroment == null) {
        envInit();
    }
    const key = string(name);
    const e = can_enviroment.?;

    var i: usize = 0;
    while (i < e.len) : (i += 1) {
        if (equal(e.keys[i], key)) {
            return e.values[i];
        }
    }
    panicMsg("name is not defined in the environment");
    return nilValue();
}
