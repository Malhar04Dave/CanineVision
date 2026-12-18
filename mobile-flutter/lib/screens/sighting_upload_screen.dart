import 'package:dio/dio.dart';
import 'package:file_selector/file_selector.dart';
import 'package:flutter/material.dart';
import 'package:latlong2/latlong.dart';
import '../services/api_service.dart';

class SightingUploadScreen extends StatefulWidget {
  final LatLng initialLocation;
  const SightingUploadScreen({super.key, required this.initialLocation});

  @override
  State<SightingUploadScreen> createState() => _SightingUploadScreenState();
}

class _SightingUploadScreenState extends State<SightingUploadScreen> {
  XFile? _pickedFile;
  late final TextEditingController _latCtrl;
  late final TextEditingController _lonCtrl;
  bool _submitting = false;
  String? _statusMessage;

  @override
  void initState() {
    super.initState();
    _latCtrl = TextEditingController(
      text: widget.initialLocation.latitude.toStringAsFixed(6),
    );
    _lonCtrl = TextEditingController(
      text: widget.initialLocation.longitude.toStringAsFixed(6),
    );
  }

  Future<void> _pickImage() async {
    const typeGroup = XTypeGroup(
      label: 'images',
      extensions: ['jpg', 'jpeg', 'png'],
    );
    final file = await openFile(acceptedTypeGroups: [typeGroup]);
    if (file != null) {
      setState(() => _pickedFile = file);
    }
  }

  Future<void> _submit() async {
    if (_pickedFile == null) return;
    setState(() {
      _submitting = true;
      _statusMessage = null;
    });

    try {
      final result = await ApiService.instance.uploadSighting(
        imageFile: _pickedFile!,
        lat: double.parse(_latCtrl.text.trim()),
        lon: double.parse(_lonCtrl.text.trim()),
      );

      if (!mounted) return;
      final summary = result.isNewDog
          ? 'New dog registered (${result.dogId.substring(0, 8)})!'
          : 'Matched existing dog (${result.dogId.substring(0, 8)}) • Similarity: ${(result.similarityScore! * 100).toStringAsFixed(1)}%';

      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            result.anomalyFlag
                ? '$summary ⚠️ Anomaly: ${result.anomalyReason}'
                : summary,
          ),
        ),
      );
      Navigator.of(context).pop(true);
    } on DioException catch (e) {
      setState(() {
        _statusMessage =
            e.response?.data?['error']?.toString() ?? 'Upload failed: ${e.message}';
      });
    } finally {
      if (mounted) setState(() => _submitting = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      appBar: AppBar(title: const Text('Report Dog Sighting')),
      body: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 480),
          child: Padding(
            padding: const EdgeInsets.all(24),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                OutlinedButton.icon(
                  icon: const Icon(Icons.image),
                  label: Text(_pickedFile == null
                      ? 'Select Dog Photo'
                      : 'Selected: ${_pickedFile!.name}'),
                  onPressed: _pickImage,
                ),
                const SizedBox(height: 16),
                Row(
                  children: [
                    Expanded(
                      child: TextField(
                        controller: _latCtrl,
                        decoration: const InputDecoration(
                          labelText: 'Latitude',
                          border: OutlineInputBorder(),
                        ),
                      ),
                    ),
                    const SizedBox(width: 12),
                    Expanded(
                      child: TextField(
                        controller: _lonCtrl,
                        decoration: const InputDecoration(
                          labelText: 'Longitude',
                          border: OutlineInputBorder(),
                        ),
                      ),
                    ),
                  ],
                ),
                if (_statusMessage != null) ...[
                  const SizedBox(height: 12),
                  Text(_statusMessage!, style: const TextStyle(color: Colors.red)),
                ],
                const SizedBox(height: 24),
                FilledButton.icon(
                  icon: const Icon(Icons.cloud_upload),
                  label: Text(_submitting ? 'Running YOLO & Re-ID...' : 'Submit Sighting'),
                  onPressed: (_pickedFile == null || _submitting) ? null : _submit,
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}
