//! Cantonese runtime written in Zig.
//!
//! The generated program imports this file and uses `Value` for every
//! Cantonese value.  Memory is intentionally never reclaimed: a Cantonese
//! program is a short-lived executable, so leaking values is acceptable and
//! keeps the generated code simple.

const std = @import("std");

pub const list = @import("std/list.zig");
pub const map = @import("std/map.zig");

pub const allocator = std.heap.page_allocator;

pub fn alloc(comptime T: type) *T {
    return allocator.create(T) catch oom();
}

pub fn allocSlice(comptime T: type, n: usize) []T {
    const len = if (n == 0) 1 else n;
    return allocator.alloc(T, len) catch oom();
}

pub fn reallocSlice(comptime T: type, old: []T, n: usize) []T {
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
    function,
    class,
    instance,
    environment,
};

pub const String = struct {
    data: []const u8,
};

/// Internal attribute table used by instances.  This is not a Cantonese
/// value: user-visible maps live in `std/map.zig` as a builtin class.
pub const Fields = struct {
    len: usize,
    capacity: usize,
    keys: []Value,
    values: []Value,
};

/// Call arguments for Cantonese functions and methods.  Positional arguments
/// are bound in order; named arguments (written `name=value` at the call site)
/// are matched against parameter names by the generated function prologue.
pub const Args = struct {
    positional: []const Value = &.{},
    named_keys: []const []const u8 = &.{},
    named_values: []const Value = &.{},
};

/// Resolve a parameter: a named argument wins, otherwise fall back to the
/// positional argument at `position`, and finally to `nil`.
pub fn arg(args: Args, name: []const u8, position: usize) Value {
    var i: usize = 0;
    while (i < args.named_keys.len and i < args.named_values.len) : (i += 1) {
        if (std.mem.eql(u8, args.named_keys[i], name)) return args.named_values[i];
    }
    if (position < args.positional.len) return args.positional[position];
    return nilValue();
}

pub const NativeFn = *const fn (Args) Value;
pub const Constructor = *const fn (*Instance, []const Value) void;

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
    constructor: ?Constructor,
};

pub const Instance = struct {
    cls: *Class,
    fields: *Fields,
    native: ?*anyopaque,
};

pub const Value = union(Tag) {
    nil: void,
    boolean: bool,
    integer: i64,
    float: f64,
    string: *String,
    function: *Function,
    class: *Class,
    instance: *Instance,
    environment: void,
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
    return list.fromValues(items);
}

pub fn mapFrom(keys: []const Value, values: []const Value) Value {
    return map.fromValues(keys, values);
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
        .constructor = null,
    };
    return .{ .class = klass };
}

pub fn classSetConstructor(cls: Value, constructor: Constructor) void {
    requireClass(cls).constructor = constructor;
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

fn newFields() *Fields {
    const fields = alloc(Fields);
    fields.* = .{
        .len = 0,
        .capacity = 4,
        .keys = allocSlice(Value, 4),
        .values = allocSlice(Value, 4),
    };
    return fields;
}

fn fieldsSet(fields: *Fields, key: Value, value: Value) void {
    var i: usize = 0;
    while (i < fields.len) : (i += 1) {
        if (equal(fields.keys[i], key)) {
            fields.values[i] = value;
            return;
        }
    }
    if (fields.len == fields.capacity) {
        fields.capacity *= 2;
        fields.keys = reallocSlice(Value, fields.keys, fields.capacity);
        fields.values = reallocSlice(Value, fields.values, fields.capacity);
    }
    fields.keys[fields.len] = key;
    fields.values[fields.len] = value;
    fields.len += 1;
}

fn fieldsGet(fields: *Fields, key: Value) ?Value {
    var i: usize = 0;
    while (i < fields.len) : (i += 1) {
        if (equal(fields.keys[i], key)) return fields.values[i];
    }
    return null;
}

fn applyDefaults(klass: *Class, fields: *Fields) void {
    if (klass.parent) |parent| applyDefaults(parent, fields);
    var i: usize = 0;
    while (i < klass.attr_count) : (i += 1) {
        fieldsSet(fields, string(klass.attr_names[i]), klass.attr_defaults[i]);
    }
}

/// Allocate an instance without running its constructor.  Builtin classes use
/// this to attach native storage before their constructor runs.
pub fn allocInstance(klass: *Class) *Instance {
    const instance = alloc(Instance);
    const fields = newFields();
    instance.* = .{ .cls = klass, .fields = fields, .native = null };
    applyDefaults(klass, fields);
    return instance;
}

pub fn classInstantiate(cls: Value, keys: []const []const u8, values: []const Value) Value {
    const klass = requireClass(cls);
    const instance = allocInstance(klass);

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

fn invokeMethod(method: *Method, object: Value, args: Args) Value {
    const positional = allocSlice(Value, args.positional.len + 1);
    positional[0] = object;
    @memcpy(positional[1 .. args.positional.len + 1], args.positional);
    return method.native(.{
        .positional = positional,
        .named_keys = args.named_keys,
        .named_values = args.named_values,
    });
}

pub fn callMethod(object: Value, name: []const u8, args: Args) Value {
    if (object == .environment) {
        return callValue(envGet(name), args);
    }
    const instance = switch (object) {
        .instance => |i| i,
        else => panicMsg("value has no methods"),
    };
    const method = findMethod(instance.cls, name) orelse panicMsg("method not found");
    return invokeMethod(method, object, args);
}

pub fn tryCallMethod(object: Value, name: []const u8, args: Args) ?Value {
    if (object == .environment) {
        const callee = envFind(name) orelse return null;
        return callValue(callee, args);
    }
    const instance = switch (object) {
        .instance => |i| i,
        else => return null,
    };
    const method = findMethod(instance.cls, name) orelse return null;
    return invokeMethod(method, object, args);
}

fn callClass(klass: *Class, args: Args) Value {
    if (klass.constructor) |constructor| {
        const instance = allocInstance(klass);
        constructor(instance, args.positional);
        return .{ .instance = instance };
    }

    // User-defined classes record their parameters as attributes, so bind
    // positional arguments to the declared attribute order and named
    // arguments by attribute name.
    const instance = allocInstance(klass);
    const result: Value = .{ .instance = instance };
    var i: usize = 0;
    while (i < args.positional.len and i < klass.attr_count) : (i += 1) {
        setAttr(result, klass.attr_names[i], args.positional[i]);
    }
    i = 0;
    while (i < args.named_keys.len and i < args.named_values.len) : (i += 1) {
        setAttr(result, args.named_keys[i], args.named_values[i]);
    }
    return result;
}

pub fn callValue(callee: Value, args: Args) Value {
    return switch (callee) {
        .function => |function| function.native(args),
        .class => |klass| callClass(klass, args),
        else => panicMsg("value is not callable"),
    };
}

pub fn typeName(value: Value) []const u8 {
    return switch (value) {
        .nil => "NoneType",
        .boolean => "bool",
        .integer => "int",
        .float => "float",
        .string => "str",
        .function => "function",
        .class => "class",
        .environment => "environment",
        .instance => |instance| blk: {
            if (list_class == instance.cls) break :blk "list";
            if (map_class == instance.cls) break :blk "dict";
            break :blk "instance";
        },
    };
}

pub fn truthy(value: Value) bool {
    return switch (value) {
        .nil => false,
        .boolean => |b| b,
        .integer => |i| i != 0,
        .float => |f| f != 0.0,
        .string => |s| s.data.len != 0,
        .instance => blk: {
            if (tryCallMethod(value, "__len__", .{})) |length| {
                break :blk truthy(length);
            }
            break :blk true;
        },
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
        .instance => blk: {
            if (tryCallMethod(a, "__eq__", .{ .positional = &.{b} })) |result| break :blk truthy(result);
            if (tryCallMethod(b, "__eq__", .{ .positional = &.{a} })) |result| break :blk truthy(result);
            break :blk a.instance == b.instance;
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
    if (a == .instance) {
        if (tryCallMethod(a, "__add__", .{ .positional = &.{b} })) |result| return result;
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
    if (a == .instance) {
        if (tryCallMethod(a, "__add__", .{ .positional = &.{b} })) |result| return result;
    }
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

pub fn indexToInt(key: Value, length: usize) usize {
    if (key != .integer) panicMsg("sequence index must be an integer");
    var position = key.integer;
    if (position < 0) position += @intCast(length);
    if (position < 0 or position >= @as(i64, @intCast(length))) panicMsg("index out of range");
    return @intCast(position);
}

pub fn index(container: Value, key: Value) Value {
    switch (container) {
        .string => |str| {
            const i = indexToInt(key, str.data.len);
            return string(str.data[i .. i + 1]);
        },
        .instance => {
            if (tryCallMethod(container, "__getitem__", .{ .positional = &.{key} })) |result| return result;
            panicMsg("value is not subscriptable");
        },
        else => panicMsg("value is not subscriptable"),
    }
}

pub fn setIndex(container: Value, key: Value, value: Value) void {
    switch (container) {
        .instance => {
            if (tryCallMethod(container, "__setitem__", .{ .positional = &.{ key, value } })) |_| return;
            panicMsg("value does not support item assignment");
        },
        else => panicMsg("value does not support item assignment"),
    }
}

pub fn attr(object: Value, name: []const u8) Value {
    return switch (object) {
        .environment => envGet(name),
        .instance => |instance| fieldsGet(instance.fields, string(name)) orelse panicMsg("attribute not found"),
        else => panicMsg("value has no attributes"),
    };
}

pub fn setAttr(object: Value, name: []const u8, value: Value) void {
    switch (object) {
        .instance => |instance| fieldsSet(instance.fields, string(name), value),
        else => panicMsg("value does not support attribute assignment"),
    }
}

pub fn expectList(value: Value) *list.ListData {
    return list.asData(value);
}

fn printValue(w: *std.Io.Writer, value: Value) void {
    printValueFallible(w, value) catch {};
}

pub fn writeValue(w: *std.Io.Writer, value: Value) void {
    printValue(w, value);
}

fn printValueFallible(w: *std.Io.Writer, value: Value) !void {
    switch (value) {
        .nil => try w.writeAll("None"),
        .boolean => |b| try w.writeAll(if (b) "True" else "False"),
        .integer => |i| try w.print("{d}", .{i}),
        .float => |f| try w.print("{d}", .{f}),
        .string => |s| try w.writeAll(s.data),
        .function => |f| try w.print("<function {s}>", .{f.name}),
        .class => |c| try w.print("<class {s}>", .{c.name}),
        .environment => try w.writeAll("<environment>"),
        .instance => |instance| {
            if (tryCallMethod(value, "__repr__", .{})) |repr| {
                switch (repr) {
                    .string => |s| try w.writeAll(s.data),
                    else => try w.print("<instance {s}>", .{instance.cls.name}),
                }
            } else {
                try w.print("<instance {s}>", .{instance.cls.name});
            }
        },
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

pub var list_class: ?*Class = null;
pub var map_class: ?*Class = null;

fn builtinSqrt(args: Args) Value {
    if (args.positional.len < 1) panicMsg("sqrt expects 1 argument");
    const value = args.positional[0];
    if (!isNumber(value)) panicMsg("sqrt expects a number");
    const x = asDouble(value);
    if (x < 0.0) panicMsg("math domain error");
    return floating(std.math.sqrt(x));
}

fn installSqrt() Value {
    return functionValue("sqrt", builtinSqrt);
}

fn installEnvironment() Value {
    return .{ .environment = {} };
}

pub const builtin = struct {
    name: []const u8,
    install: *const fn () Value,
};

pub const can_builtins = [_]builtin{
    .{ .name = "sqrt", .install = installSqrt },
    .{ .name = "list", .install = list.install },
    .{ .name = "map", .install = map.install },
    .{ .name = "阿", .install = installEnvironment },
};
pub var can_enviroment: ?*Fields = null;

pub fn envInit() void {
    if (can_enviroment != null)
        return;
    const env = newFields();
    can_enviroment = env;

    for (can_builtins) |b| {
        fieldsSet(env, string(b.name), b.install());
    }
}

pub fn envFind(name: []const u8) ?Value {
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
    return null;
}

pub fn envGet(name: []const u8) Value {
    return envFind(name) orelse panicMsg("name is not defined in the environment");
}

pub fn envSet(name: []const u8, value: Value) void {
    if (can_enviroment == null) {
        envInit();
    }
    fieldsSet(can_enviroment.?, string(name), value);
}
