import 'dart:convert';
import 'dart:ffi';
import 'dart:isolate';
import 'dart:typed_data';

import 'package:flutter/material.dart';

class Sale {
  final int id, product, quantity, cents;
  final String name;
  Sale(this.id, this.product, this.name, this.quantity, this.cents);
  Sale.fromJson(Map<String, dynamic> j)
    : id = j['id'] as int,
      product = j['product'] as int,
      name = j['name'] as String,
      quantity = j['quantity'] as int,
      cents = j['cents'] as int;
}

const words = [
  'Green',
  'Black',
  'Mint',
  'Butter',
  'Lemon',
  'Ginger',
  'Red',
  'Honey',
];
const kinds = ['Tea', 'Rice', 'Soap', 'Biscuit', 'Oil'];
List<Sale> makeSales(int count) {
  var state = 42;
  int next(int limit) {
    state = (state * 1103515245 + 12345) & 0x7fffffff;
    return (state >> 8) % limit;
  }

  return List.generate(count, (id) {
    final p = next(10000);
    final q = next(9) + 1;
    return Sale(
      id,
      p,
      '${words[p % 8]} ${kinds[p % 5]} $p',
      q,
      next(100000) + 1,
    );
  }, growable: false);
}

int report(List<Sale> sales) {
  final totals = <int, int>{};
  for (final s in sales) {
    final net = s.quantity * s.cents;
    totals[s.product] = (totals[s.product] ?? 0) + net + (net * 5 + 50) ~/ 100;
  }
  final best = totals.entries.toList()
    ..sort((a, b) {
      final c = b.value.compareTo(a.value);
      return c != 0 ? c : a.key.compareTo(b.key);
    });
  var sum = 0;
  for (var i = 0; i < 100; i++) {
    sum += (i + 1) * (best[i].key + best[i].value);
  }
  return sum;
}

int sortSales(List<Sale> sales) {
  final list = sales.toList(growable: false);
  list.sort((a, b) {
    var c = a.name.compareTo(b.name);
    if (c != 0) return c;
    c = b.cents.compareTo(a.cents);
    return c != 0 ? c : a.id.compareTo(b.id);
  });
  var sum = 0;
  for (var i = 0; i < list.length; i += 1000) {
    sum += (i ~/ 1000 + 1) * list[i].id;
  }
  return sum;
}

final decoder = const Utf8Decoder().fuse(const JsonDecoder());
int parse(Uint8List json) {
  final list = [
    for (final j in decoder.convert(json) as List)
      Sale.fromJson(j as Map<String, dynamic>),
  ];
  var sum = 0;
  for (final s in list) {
    sum += s.cents * s.quantity + s.name.length;
  }
  return sum;
}

int search(List<Sale> sales, String text) {
  final t = text.toLowerCase();
  var sum = 0;
  for (final s in sales) {
    if (s.name.toLowerCase().contains(t)) sum += s.id;
  }
  return sum;
}

int numbers() {
  const size = 400;
  var total = 0;
  for (var y = 0; y < size; y++) {
    for (var x = 0; x < size; x++) {
      final cx = x / size * 3.0 - 2.0, cy = y / size * 2.0 - 1.0;
      var a = 0.0, b = 0.0, n = 0;
      while (a * a + b * b <= 4.0 && n < 200) {
        final t = a * a - b * b + cx;
        b = 2.0 * a * b + cy;
        a = t;
        n++;
      }
      total += n;
    }
  }
  return total;
}

String bench() {
  final lib = DynamicLibrary.open('libheavy.so');
  final rust = lib.lookupFunction<Int64 Function(Int64), int Function(int)>(
    'run',
  );
  final len = lib.lookupFunction<Int64 Function(), int Function()>(
    'json_len',
  )();
  final ptr = lib
      .lookupFunction<Pointer<Uint8> Function(), Pointer<Uint8> Function()>(
        'json_ptr',
      )();
  final json = Uint8List.fromList(ptr.asTypedList(len));
  final sales = makeSales(500000);
  final jobs = <(String, int Function())>[
    ('report', () => report(sales)),
    ('sort', () => sortSales(sales)),
    ('json', () => parse(json)),
    ('search', () => search(sales, 'mint tea')),
    ('numbers', numbers),
  ];
  final out = StringBuffer();
  for (final (i, (name, dart)) in jobs.indexed) {
    final d = <int>[], r = <int>[];
    int time(int Function() f, List<int> to, int round) {
      final w = Stopwatch()..start();
      final v = f();
      final us = w.elapsedMicroseconds;
      if (round >= 3) to.add(us); // the first rounds warm up
      return v;
    }

    for (var round = 0; round < 14; round++) {
      final int a, b;
      if (round.isEven) {
        a = time(dart, d, round);
        b = time(() => rust(i), r, round);
      } else {
        b = time(() => rust(i), r, round);
        a = time(dart, d, round);
      }
      if (a != b) return 'BENCH $name DIFFERENT $a $b';
    }
    d.sort();
    r.sort();
    String f(List<int> t) =>
        '${t[t.length ~/ 2] / 1000} (${t.first / 1000}-${t.last / 1000})';
    final line =
        'BENCH $name dart ${f(d)} rust ${f(r)} times ${(d[5] / r[5]).toStringAsFixed(2)}';
    print(line);
    out.writeln(line);
  }
  print('BENCH done json_bytes $len');
  return out.toString();
}

void main() => runApp(const App());

class App extends StatefulWidget {
  const App({super.key});
  @override
  State<App> createState() => _S();
}

class _S extends State<App> {
  String text = 'Running, keep this open';
  @override
  void initState() {
    super.initState();
    Future.delayed(const Duration(seconds: 2), () async {
      final t = await Isolate.run(bench);
      setState(() => text = t);
    });
  }

  @override
  Widget build(BuildContext c) => MaterialApp(
    home: Scaffold(
      body: SafeArea(
        child: Padding(padding: const EdgeInsets.all(16), child: Text(text)),
      ),
    ),
  );
}
