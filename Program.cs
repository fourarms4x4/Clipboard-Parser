using System;
using System.IO;
using System.Text;
using System.Threading;
using System.Threading.Tasks;
using System.Windows.Forms;
using Windows.ApplicationModel.DataTransfer;
using Windows.Storage.Streams;
using System.Drawing;
using System.Drawing.Imaging;

namespace ClipboardParser
{
    class Program
    {
        [STAThread]
        static async Task Main(string[] args)
        {
            Console.WriteLine("Clipboard Parser Tool (C#)");
            Console.WriteLine("--------------------------");

            // 1. Select Directory
            string? saveDirectory = GetSaveDirectory();
            if (string.IsNullOrEmpty(saveDirectory))
            {
                Console.WriteLine("No directory selected. Exiting.");
                return;
            }
            Console.WriteLine($"Saving to: {saveDirectory}");

            // 2. Access Clipboard History
            Console.WriteLine("Accessing Windows Clipboard History...");
            
            ClipboardHistoryItemsResult historyResult;
            try 
            {
                historyResult = await Windows.ApplicationModel.DataTransfer.Clipboard.GetHistoryItemsAsync();
            }
            catch (Exception ex)
            {
                Console.WriteLine($"CRITICAL ERROR: Could not access Clipboard API. {ex.Message}");
                return;
            }
            
            if (historyResult.Status != ClipboardHistoryItemsResultStatus.Success)
            {
                Console.WriteLine($"Error accessing history: {historyResult.Status}");
                Console.WriteLine("Please ensure Clipboard History is enabled in Windows Settings (Win+V).");
                return;
            }

            var items = historyResult.Items;
            if (items.Count == 0)
            {
                Console.WriteLine("Clipboard history is empty.");
                return;
            }

            Console.WriteLine($"Found {items.Count} items in history.");

            int index = 0;
            StringBuilder textCollector = new StringBuilder();
            string sessionTimestamp = DateTime.Now.ToString("yyyyMMdd-HHmmss");

            foreach (var item in items)
            {
                var content = item.Content;

                // Handle Text
                if (content.Contains(StandardDataFormats.Text))
                {
                    try
                    {
                        string text = await content.GetTextAsync();
                        if (!string.IsNullOrWhiteSpace(text))
                        {
                            textCollector.AppendLine($"--- Item {index} ---");
                            textCollector.AppendLine(text);
                            textCollector.AppendLine(new string('-', 30));
                            textCollector.AppendLine();
                            Console.WriteLine($"[{index}] Collected Text");
                        }
                    }
                    catch (Exception ex)
                    {
                        Console.WriteLine($"[{index}] Error reading text: {ex.Message}");
                    }
                }
                // Handle Images (Bitmap)
                else if (content.Contains(StandardDataFormats.Bitmap))
                {
                    await SaveImage(content, saveDirectory, sessionTimestamp, index);
                }
                else
                {
                    Console.WriteLine($"[{index}] Skipped: Unsupported format.");
                }

                index++;
            }

            if (textCollector.Length > 0)
            {
                string textFilename = $"clipboard_text_{sessionTimestamp}.txt";
                string textPath = Path.Combine(saveDirectory, textFilename);
                await File.WriteAllTextAsync(textPath, textCollector.ToString());
                Console.WriteLine($"\nSaved all text to: {textFilename}");
            }

            Console.WriteLine("\nDone. Press Enter to exit.");
            Console.ReadLine();
        }

        static string? GetSaveDirectory()
        {
            Console.WriteLine("Opening folder selection dialog...");
            string? selectedPath = null;

            // Run dialog on a dedicated STA thread to ensure it works correctly in a Console App
            Thread t = new Thread(() => {
                try 
                {
                    using (var dialog = new FolderBrowserDialog())
                    {
                        dialog.Description = "Select a folder to save clipboard contents";
                        dialog.UseDescriptionForTitle = true;
                        
                        // Try to make it a top-level window
                        if (dialog.ShowDialog() == DialogResult.OK)
                        {
                            selectedPath = dialog.SelectedPath;
                        }
                    }
                }
                catch (Exception ex)
                {
                    Console.WriteLine($"Error showing dialog: {ex.Message}");
                }
            });

            t.SetApartmentState(ApartmentState.STA);
            t.Start();
            t.Join();

            if (!string.IsNullOrEmpty(selectedPath))
            {
                return selectedPath;
            }

            // Fallback to manual input
            Console.WriteLine("Dialog cancelled or failed.");
            Console.Write("Please enter the directory path manually: ");
            string? input = Console.ReadLine();
            if (!string.IsNullOrWhiteSpace(input) && Directory.Exists(input))
            {
                return input;
            }

            return null;
        }

        static async Task SaveImage(DataPackageView content, string directory, string timestamp, int index)
        {
            try
            {
                var streamRef = await content.GetBitmapAsync();
                using (var stream = await streamRef.OpenReadAsync())
                using (var netStream = stream.AsStreamForRead())
                using (var image = Image.FromStream(netStream))
                {
                    string filename = $"image_{timestamp}_{index}.png";
                    string path = Path.Combine(directory, filename);
                    image.Save(path, ImageFormat.Png);
                    Console.WriteLine($"[{index}] Saved Image: {filename}");
                }
            }
            catch (Exception ex)
            {
                Console.WriteLine($"[{index}] Error saving image: {ex.Message}");
            }
        }
    }
}
